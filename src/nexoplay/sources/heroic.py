"""Fonte Heroic Games Launcher (Epic, GOG e Amazon).

Lê os JSONs locais do Heroic de forma tolerante: a biblioteca em
cache mostra também jogos não instalados, para navegar sem baixar.
A abertura usa o protocolo ``heroic://launch`` do próprio Heroic.
"""

from __future__ import annotations

import json
from pathlib import Path

from ..config import Config
from ..models import Game

# (arquivo relativo, loja) conhecidos nas versões atuais do Heroic.
_LIBRARY_FILES = (
    ("store_cache/legendary_library.json", "epic"),
    ("store_cache/gog_library.json", "gog"),
    ("store_cache/nile_library.json", "amazon"),
)
_INSTALLED_FILES = (
    ("legendaryConfig/legendary/installed.json", "epic"),
    ("gog_store/installed.json", "gog"),
)


def _load_json(path: Path):
    try:
        return json.loads(path.read_text(encoding="utf-8", errors="ignore"))
    except (OSError, ValueError):
        return None


def _entries(payload) -> list[dict]:
    if isinstance(payload, dict):
        library = payload.get("library")
        if isinstance(library, list):
            return [e for e in library if isinstance(e, dict)]
        return [v for v in payload.values() if isinstance(v, dict)]
    if isinstance(payload, list):
        return [e for e in payload if isinstance(e, dict)]
    return []


def discover(config: Config) -> list[Game]:
    root = config.expand(config.heroic_path)
    installed_ids: set[str] = set()
    for relative, _store in _INSTALLED_FILES:
        for entry in _entries(_load_json(root / relative)):
            app_name = entry.get("app_name") or entry.get("appName")
            if app_name:
                installed_ids.add(str(app_name))

    games: dict[str, Game] = {}
    for relative, store in _LIBRARY_FILES:
        for entry in _entries(_load_json(root / relative)):
            app_name = str(entry.get("app_name") or entry.get("appName") or "")
            title = str(entry.get("title") or entry.get("name") or "")
            if not app_name or not title:
                continue
            games[app_name] = Game(
                id=f"heroic:{store}:{app_name}",
                title=title,
                source="heroic",
                installed=bool(entry.get("is_installed"))
                or app_name in installed_ids,
                cover=str(
                    entry.get("art_square")
                    or entry.get("art_cover")
                    or entry.get("cover")
                    or ""
                ),
                launch_command=[
                    "xdg-open",
                    f"heroic://launch?appName={app_name}&runner={store}",
                ],
                platform=store.upper(),
            )
    return sorted(games.values(), key=lambda g: g.title.lower())
