"""Modelo de domínio compartilhado por todas as fontes de jogos."""

from __future__ import annotations

from dataclasses import asdict, dataclass, field

SOURCES = ("steam", "heroic", "lutris", "hydra", "roms")

SOURCE_LABELS = {
    "steam": "Steam",
    "heroic": "Heroic · Epic/GOG",
    "lutris": "Lutris · Ubisoft e outros",
    "hydra": "Hydra",
    "roms": "ROMs · EmuDeck",
}


@dataclass
class Game:
    """Um jogo descoberto em qualquer fonte.

    ``launch_command`` é a lista de argumentos executada ao abrir o jogo.
    Para jogos Steam o comando delega à própria Steam
    (``steam -applaunch <appid>``), preservando Proton, overlay e
    Steam Input. Nenhum comando vem do cliente web: ele é montado
    somente no servidor, a partir dos dados locais da fonte.
    """

    id: str
    title: str
    source: str
    installed: bool = False
    cover: str = ""
    launch_command: list[str] = field(default_factory=list)
    playtime_minutes: int = 0
    last_played: int = 0
    platform: str = ""

    def to_dict(self) -> dict:
        data = asdict(self)
        data["source_label"] = SOURCE_LABELS.get(self.source, self.source)
        data["launch_preview"] = " ".join(self.launch_command)
        return data
