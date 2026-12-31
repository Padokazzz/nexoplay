"""Ponto de entrada: sobe o servidor local e abre a interface.

Uso:
    nexoplay              abre a central no navegador padrão
    nexoplay --kiosk      tenta abrir em tela cheia (Chromium/Chrome)
    nexoplay --demo       força a biblioteca de demonstração
    nexoplay --no-browser só o servidor (útil para testes/SSH)
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import threading
import webbrowser

from .config import Config
from .server import serve


def _open_kiosk(url: str) -> bool:
    for browser in ("chromium", "chromium-browser", "google-chrome", "brave"):
        path = shutil.which(browser)
        if path:
            subprocess.Popen(
                [path, f"--app={url}", "--start-fullscreen"],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                start_new_session=True,
            )
            return True
    return False


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="nexoplay", description=__doc__)
    parser.add_argument("--port", type=int, default=8971)
    parser.add_argument("--demo", action="store_true")
    parser.add_argument("--kiosk", action="store_true")
    parser.add_argument("--no-browser", action="store_true")
    args = parser.parse_args(argv)

    config = Config.load()
    if args.demo:
        config.demo_mode = True

    server = serve(config, port=args.port)
    url = f"http://127.0.0.1:{args.port}/"
    summary = server.library.summary()
    print(f"NexoPlay em {url}")
    print(
        f"Biblioteca: {summary['total']} jogos "
        f"({summary['installed']} instalados)"
        + (" — demonstração" if summary["demo"] else "")
    )
    print("Ctrl+C para encerrar.")

    if not args.no_browser:
        def open_ui() -> None:
            if not (args.kiosk and _open_kiosk(url)):
                webbrowser.open(url)

        threading.Timer(0.6, open_ui).start()

    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\nEncerrado.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
