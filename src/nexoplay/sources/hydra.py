"""Fonte Hydra.

O Hydra não publica uma API oficial para lançadores de terceiros,
então a integração lê os dados locais dele de forma tolerante:
arquivos JSON sob ``~/.config/hydra`` são varridos em busca de
entradas com título e identificador, e downloads concluídos marcam
o jogo como instalado. Se o Hydra mudar o formato interno, esta é
a única fonte que pode precisar de ajuste — as demais não são
afetadas. A abertura delega ao executável ``hydra`` quando presente.
"""

from __future__ import annotations

import json
from pathlib import Path

from ..config import Config
from ..models import Game

_MAX_FILES = 200
_MAX_BYTES = 8 * 1024 * 1024


def _walk(node, found: list[dict]) -> None:
    if isinstance(node, dict):
        title = node.get("title") or node.get("name")
        object_id = node.get("objectId") or node.get("object_id") or node.get("id")
        if title and object_id and isinstance(title, str):
            found.append(node)
        for value in node.values():
            _walk(value, found)
    elif isinstance(node, list):
        for item in node:
            _walk(item, found)


def discover(config: Config) -> list[Game]:
    root = config.expand(config.hydra_path)
    if not root.is_dir():
        return []
    games: dict[str, Game] = {}
    scanned = 0
    for path in sorted(root.rglob("*.json")):
        if scanned >= _MAX_FILES:
            break
        try:
            if path.stat().st_size > _MAX_BYTES:
                continue
            payload = json.loads(path.read_text(encoding="utf-8", errors="ignore"))
        except (OSError, ValueError):
            continue
        scanned += 1
        entries: list[dict] = []
        _walk(payload, entries)
        for entry in entries:
            title = str(entry.get("title") or entry.get("name") or "")
            object_id = str(
                entry.get("objectId") or entry.get("object_id") or entry.get("id")
            )
            if not title or not object_id:
                continue
            downloaded = bool(
                entry.get("downloaded")
                or entry.get("isDownloaded")
                or entry.get("executablePath")
            )
            existing = games.get(object_id)
            if existing:
                existing.installed = existing.installed or downloaded
                continue
            games[object_id] = Game(
                id=f"hydra:{object_id}",
                title=title,
                source="hydra",
                installed=downloaded,
                cover=str(entry.get("coverImageUrl") or entry.get("cover") or ""),
                launch_command=["hydra", "--launch", object_id],
                platform="Hydra",
            )
    return sorted(games.values(), key=lambda g: g.title.lower())
