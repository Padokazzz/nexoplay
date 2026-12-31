"""Abertura de jogos.

O cliente web envia somente o ``id`` do jogo; o comando executado
é o que a fonte montou no servidor a partir dos dados locais.
Nenhum comando arbitrário vindo da rede é executado. Jogos de
demonstração são apenas simulados.
"""

from __future__ import annotations

import os
import subprocess

from .models import Game


def launch(game: Game) -> dict:
    if game.id.startswith("demo:"):
        return {
            "ok": True,
            "simulated": True,
            "message": f"Demonstração: '{game.title}' seria aberto agora.",
            "command": " ".join(game.launch_command),
        }
    if not game.launch_command:
        return {"ok": False, "message": "Este jogo não tem comando de abertura."}
    if os.environ.get("NEXOPLAY_DRY_RUN") == "1":
        return {
            "ok": True,
            "simulated": True,
            "message": f"Modo de teste: '{game.title}' seria aberto agora.",
            "command": " ".join(game.launch_command),
        }
    try:
        subprocess.Popen(
            game.launch_command,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            start_new_session=True,
        )
    except OSError as error:
        return {
            "ok": False,
            "message": f"Não consegui abrir '{game.title}': {error.strerror or error}",
            "command": " ".join(game.launch_command),
        }
    return {
        "ok": True,
        "simulated": False,
        "message": f"Abrindo '{game.title}'...",
        "command": " ".join(game.launch_command),
    }
