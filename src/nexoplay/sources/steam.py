"""Fonte Steam.

Jogos instalados são lidos dos arquivos locais
(``libraryfolders.vdf`` + ``appmanifest_*.acf``), sem rede e sem
login. A biblioteca completa (incluindo não instalados) é opcional:
se o usuário informar SteamID e chave da API Web nas Contas, o
NexoPlay consulta ``IPlayerService/GetOwnedGames`` para que ele
navegue por tudo sem precisar instalar nada. A abertura é sempre
delegada à Steam (``steam -applaunch``), que cuida de Proton,
overlay e controle.
"""

from __future__ import annotations

import json
import re
import urllib.parse
import urllib.request
from pathlib import Path

from ..config import Config
from ..models import Game

_KV = re.compile(r'"(?P<key>[^"]+)"\s+"(?P<value>[^"]*)"')


def parse_keyvalues(text: str) -> dict[str, str]:
    """Extrai pares chave/valor simples de arquivos VDF/ACF."""
    return {m.group("key").lower(): m.group("value") for m in _KV.finditer(text)}


def library_roots(steam_root: Path) -> list[Path]:
    roots = [steam_root]
    vdf = steam_root / "steamapps" / "libraryfolders.vdf"
    try:
        text = vdf.read_text(encoding="utf-8", errors="ignore")
    except OSError:
        return roots
    for key, value in parse_keyvalues(text).items():
        if key == "path":
            candidate = Path(value)
            if candidate not in roots:
                roots.append(candidate)
    # O formato antigo usa chaves numéricas com caminhos.
    for value in re.findall(r'"\d+"\s+"(/[^"]+)"', text):
        candidate = Path(value)
        if candidate not in roots:
            roots.append(candidate)
    return roots


def installed_games(steam_root: Path) -> dict[str, Game]:
    games: dict[str, Game] = {}
    for root in library_roots(steam_root):
        apps = root / "steamapps"
        if not apps.is_dir():
            continue
        for manifest in sorted(apps.glob("appmanifest_*.acf")):
            try:
                data = parse_keyvalues(
                    manifest.read_text(encoding="utf-8", errors="ignore")
                )
            except OSError:
                continue
            appid = data.get("appid", "")
            name = data.get("name", "")
            if not appid or not name:
                continue
            games[appid] = Game(
                id=f"steam:{appid}",
                title=name,
                source="steam",
                installed=True,
                cover=(
                    "https://cdn.cloudflare.steamstatic.com/steam/apps/"
                    f"{appid}/library_600x900.jpg"
                ),
                launch_command=["steam", "-applaunch", appid],
                platform="Steam",
            )
    return games


def owned_games(config: Config) -> dict[str, Game]:
    if not (config.steam_id and config.steam_api_key):
        return {}
    query = urllib.parse.urlencode(
        {
            "key": config.steam_api_key,
            "steamid": config.steam_id,
            "include_appinfo": 1,
            "include_played_free_games": 1,
            "format": "json",
        }
    )
    url = (
        "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?" + query
    )
    try:
        with urllib.request.urlopen(url, timeout=10) as response:
            payload = json.loads(response.read().decode("utf-8"))
    except Exception:
        return {}
    games: dict[str, Game] = {}
    for item in payload.get("response", {}).get("games", []):
        appid = str(item.get("appid", ""))
        name = item.get("name", "")
        if not appid or not name:
            continue
        games[appid] = Game(
            id=f"steam:{appid}",
            title=name,
            source="steam",
            installed=False,
            cover=(
                "https://cdn.cloudflare.steamstatic.com/steam/apps/"
                f"{appid}/library_600x900.jpg"
            ),
            launch_command=["steam", "-applaunch", appid],
            playtime_minutes=int(item.get("playtime_forever", 0) or 0),
            last_played=int(item.get("rtime_last_played", 0) or 0),
            platform="Steam",
        )
    return games


def discover(config: Config) -> list[Game]:
    merged = owned_games(config)
    for appid, game in installed_games(config.expand(config.steam_path)).items():
        if appid in merged:
            merged[appid].installed = True
        else:
            merged[appid] = game
    return sorted(merged.values(), key=lambda g: g.title.lower())
