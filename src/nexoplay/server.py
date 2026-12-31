"""Servidor local da interface.

Escuta somente em 127.0.0.1: a central é um aplicativo de uso
pessoal na própria máquina/TV, não um serviço de rede. Endpoints:

- ``GET  /api/games``    biblioteca + resumo por fonte
- ``GET  /api/config``   configuração (chave da Steam mascarada)
- ``POST /api/config``   salva campos da lista branca e recarrega
- ``POST /api/refresh``  relê todas as fontes
- ``POST /api/launch``   abre um jogo pelo id
"""

from __future__ import annotations

import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from importlib import resources
from pathlib import Path

from . import launcher
from .config import Config
from .library import Library

# importlib.resources funciona tanto no código-fonte quanto dentro
# do executável único .pyz (zipapp), onde não há arquivos reais.
STATIC_DIR = resources.files("nexoplay") / "static"
_CONTENT_TYPES = {
    ".html": "text/html; charset=utf-8",
    ".css": "text/css; charset=utf-8",
    ".js": "text/javascript; charset=utf-8",
    ".svg": "image/svg+xml",
}


class NexoPlayServer(ThreadingHTTPServer):
    daemon_threads = True

    def __init__(self, address, config: Config):
        self.config = config
        self.library = Library(config)
        super().__init__(address, Handler)


class Handler(BaseHTTPRequestHandler):
    server: NexoPlayServer

    def log_message(self, *args):  # silêncio: é um app de console
        pass

    def _send_json(self, payload: dict, status: int = 200) -> None:
        body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _read_json(self) -> dict:
        length = int(self.headers.get("Content-Length") or 0)
        if length <= 0 or length > 64 * 1024:
            return {}
        try:
            return json.loads(self.rfile.read(length).decode("utf-8"))
        except ValueError:
            return {}

    def do_GET(self) -> None:
        if self.path == "/api/games":
            library = self.server.library
            self._send_json(
                {
                    "summary": library.summary(),
                    "games": [game.to_dict() for game in library.games],
                }
            )
            return
        if self.path == "/api/config":
            self._send_json(self.server.config.public_dict())
            return
        relative = "index.html" if self.path in ("/", "") else self.path.lstrip("/")
        # Somente arquivos da raiz de static/, sem subpastas nem "..".
        if "/" in relative or "\\" in relative or relative.startswith("."):
            self._send_json({"ok": False, "message": "Não encontrado."}, 404)
            return
        target = STATIC_DIR / relative
        if not target.is_file():
            self._send_json({"ok": False, "message": "Não encontrado."}, 404)
            return
        body = target.read_bytes()
        self.send_response(200)
        self.send_header(
            "Content-Type",
            _CONTENT_TYPES.get(Path(relative).suffix, "application/octet-stream"),
        )
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self) -> None:
        if self.path == "/api/refresh":
            self.server.library.refresh()
            self._send_json({"ok": True, "summary": self.server.library.summary()})
            return
        if self.path == "/api/config":
            self.server.config.update(self._read_json())
            self.server.config.save()
            self.server.library.refresh()
            self._send_json(
                {"ok": True, "summary": self.server.library.summary()}
            )
            return
        if self.path == "/api/launch":
            game = self.server.library.by_id(str(self._read_json().get("id", "")))
            if game is None:
                self._send_json(
                    {"ok": False, "message": "Jogo não encontrado."}, 404
                )
                return
            self._send_json(launcher.launch(game))
            return
        self._send_json({"ok": False, "message": "Não encontrado."}, 404)


def serve(config: Config, port: int = 8971) -> NexoPlayServer:
    return NexoPlayServer(("127.0.0.1", port), config)
