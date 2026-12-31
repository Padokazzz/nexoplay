"""Biblioteca de demonstração.

Usada quando nenhuma fonte real é encontrada (ou com ``--demo``),
para a pessoa testar a navegação imediatamente após instalar.
É sempre rotulada como demonstração na interface e nenhum comando
dela abre jogo algum: o lançador apenas registra a simulação.
"""

from __future__ import annotations

from .models import Game

_DEMO = [
    ("Hades II", "steam", True, "Steam"),
    ("Stardew Valley", "steam", True, "Steam"),
    ("Hollow Knight: Silksong", "steam", False, "Steam"),
    ("Cyberpunk 2077", "heroic", True, "GOG"),
    ("Alan Wake 2", "heroic", False, "EPIC"),
    ("Assassin's Creed Mirage", "lutris", False, "Ubisoft Connect"),
    ("Far Cry 6", "lutris", True, "Ubisoft Connect"),
    ("Red Dead Redemption 2", "hydra", False, "Hydra"),
    ("The Witcher 3: Wild Hunt", "hydra", True, "Hydra"),
    ("God of War II", "roms", True, "PlayStation 2"),
    ("The Legend of Zelda: The Wind Waker", "roms", True, "GameCube"),
    ("Chrono Trigger", "roms", True, "Super Nintendo"),
]


def demo_games() -> list[Game]:
    return [
        Game(
            id=f"demo:{index}",
            title=title,
            source=source,
            installed=installed,
            launch_command=["nexoplay-demo", title],
            platform=platform,
        )
        for index, (title, source, installed, platform) in enumerate(_DEMO)
    ]
