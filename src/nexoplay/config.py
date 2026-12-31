"""Configuração por usuário, salva em ``~/.config/nexoplay/config.json``.

Cada pessoa instala o NexoPlay e configura as próprias contas:
nenhuma credencial fica no código nem no repositório. A chave da
API da Steam, quando informada, é guardada apenas nesse arquivo
local e nunca é devolvida integralmente pela API web.
"""

from __future__ import annotations

import json
import os
from dataclasses import asdict, dataclass, field
from pathlib import Path

# Campos que a interface web pode alterar. Qualquer outro campo
# enviado pelo cliente é ignorado (lista branca).
EDITABLE_FIELDS = (
    "steam_id",
    "steam_api_key",
    "steam_path",
    "heroic_path",
    "lutris_path",
    "hydra_path",
    "rom_dirs",
    "emulator_commands",
    "demo_mode",
)

DEFAULT_EMULATORS = {
    "ps2": "pcsx2-qt {rom}",
    "gc": "dolphin-emu -b -e {rom}",
    "wii": "dolphin-emu -b -e {rom}",
    "psp": "PPSSPPSDL {rom}",
    "psx": "duckstation-qt {rom}",
    "default": "retroarch -L {rom}",
}


def config_dir() -> Path:
    base = os.environ.get("XDG_CONFIG_HOME") or str(Path.home() / ".config")
    return Path(base) / "nexoplay"


def config_path() -> Path:
    return config_dir() / "config.json"


@dataclass
class Config:
    steam_id: str = ""
    steam_api_key: str = ""
    steam_path: str = "~/.steam/steam"
    heroic_path: str = "~/.config/heroic"
    lutris_path: str = "~/.local/share/lutris"
    hydra_path: str = "~/.config/hydra"
    rom_dirs: list[str] = field(default_factory=lambda: ["~/Emulation/roms"])
    emulator_commands: dict[str, str] = field(
        default_factory=lambda: dict(DEFAULT_EMULATORS)
    )
    demo_mode: bool = False

    @classmethod
    def load(cls, path: Path | None = None) -> "Config":
        path = path or config_path()
        try:
            raw = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return cls()
        known = {name: raw[name] for name in EDITABLE_FIELDS if name in raw}
        return cls(**known)

    def save(self, path: Path | None = None) -> Path:
        path = path or config_path()
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(
            json.dumps(asdict(self), indent=2, ensure_ascii=False) + "\n",
            encoding="utf-8",
        )
        try:
            os.chmod(path, 0o600)
        except OSError:
            pass
        return path

    def update(self, values: dict) -> None:
        for name in EDITABLE_FIELDS:
            if name not in values:
                continue
            value = values[name]
            if name == "steam_api_key" and value in ("", "********"):
                continue  # campo mascarado: mantém a chave atual
            setattr(self, name, value)

    def public_dict(self) -> dict:
        data = asdict(self)
        data["steam_api_key"] = "********" if self.steam_api_key else ""
        return data

    def expand(self, value: str) -> Path:
        return Path(os.path.expandvars(os.path.expanduser(value)))
