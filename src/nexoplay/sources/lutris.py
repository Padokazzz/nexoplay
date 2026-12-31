"""Fonte Lutris (Ubisoft Connect e demais serviços integrados).

Lê o banco SQLite local ``pga.db`` em modo somente leitura. Jogos
sincronizados aparecem mesmo sem instalação. A abertura usa o URI
``lutris:rungame/<slug>`` do próprio Lutris.
"""

from __future__ import annotations

import sqlite3
from pathlib import Path

from ..config import Config
from ..models import Game


def discover(config: Config) -> list[Game]:
    db_path = config.expand(config.lutris_path) / "pga.db"
    if not db_path.is_file():
        return []
    try:
        connection = sqlite3.connect(f"file:{db_path}?mode=ro", uri=True)
        rows = connection.execute(
            "SELECT name, slug, installed, runner, playtime, lastplayed "
            "FROM games WHERE name IS NOT NULL AND slug IS NOT NULL"
        ).fetchall()
        connection.close()
    except sqlite3.Error:
        return []
    games = []
    for name, slug, installed, runner, playtime, lastplayed in rows:
        games.append(
            Game(
                id=f"lutris:{slug}",
                title=str(name),
                source="lutris",
                installed=bool(installed),
                launch_command=["lutris", f"lutris:rungame/{slug}"],
                playtime_minutes=int((playtime or 0) * 60),
                last_played=int(lastplayed or 0),
                platform=str(runner or "Lutris"),
            )
        )
    return sorted(games, key=lambda g: g.title.lower())
