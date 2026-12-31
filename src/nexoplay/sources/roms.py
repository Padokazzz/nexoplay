"""Fonte ROMs/ISOs (pastas do EmuDeck ou qualquer pasta do usuário).

Cada subpasta de um diretório de ROMs é tratada como um console
(``ps2``, ``gc``, ``snes``...), seguindo a convenção do EmuDeck.
O comando do emulador é configurável por console nas Ajustes,
com o marcador ``{rom}`` substituído pelo caminho do arquivo.
"""

from __future__ import annotations

import shlex
from pathlib import Path

from ..config import Config
from ..models import Game

EXTENSIONS = {
    ".iso", ".chd", ".cso", ".wbfs", ".rvz", ".gcm", ".nkit",
    ".sfc", ".smc", ".nes", ".gba", ".gbc", ".gb", ".nds", ".3ds",
    ".n64", ".z64", ".v64", ".md", ".gen", ".sms", ".gg", ".pce",
    ".cue", ".bin", ".pbp", ".zip", ".7z",
}

CONSOLE_LABELS = {
    "ps2": "PlayStation 2", "psx": "PlayStation", "psp": "PSP",
    "gc": "GameCube", "wii": "Wii", "snes": "Super Nintendo",
    "nes": "NES", "gba": "Game Boy Advance", "nds": "Nintendo DS",
    "n64": "Nintendo 64", "megadrive": "Mega Drive", "genesis": "Mega Drive",
}


def _title_from_filename(path: Path) -> str:
    stem = path.stem
    for marker in (" (", " ["):
        if marker in stem:
            stem = stem.split(marker)[0]
    return stem.replace("_", " ").strip() or path.stem


def discover(config: Config) -> list[Game]:
    games: list[Game] = []
    seen: set[str] = set()
    for directory in config.rom_dirs:
        root = config.expand(directory)
        if not root.is_dir():
            continue
        for path in sorted(root.rglob("*")):
            if not path.is_file() or path.suffix.lower() not in EXTENSIONS:
                continue
            console = path.parent.name.lower()
            if console == root.name.lower():
                console = "default"
            key = str(path)
            if key in seen:
                continue
            seen.add(key)
            template = config.emulator_commands.get(
                console, config.emulator_commands.get("default", "retroarch -L {rom}")
            )
            command = [
                part.replace("{rom}", str(path)) for part in shlex.split(template)
            ]
            games.append(
                Game(
                    id=f"roms:{console}:{path.name}",
                    title=_title_from_filename(path),
                    source="roms",
                    installed=True,
                    launch_command=command,
                    platform=CONSOLE_LABELS.get(console, console.upper()),
                )
            )
    return sorted(games, key=lambda g: g.title.lower())
