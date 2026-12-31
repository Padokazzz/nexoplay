#!/usr/bin/env python3
"""Gera as imagens do README (docs/images/*.svg).

As imagens reproduzem fielmente a interface real (mesmas cores do
``app.css``, mesma estrutura de áreas e os jogos da biblioteca de
demonstração) em SVG: texto puro, versionável, leve e renderizado
diretamente pelo GitHub no README, sem binário no repositório.

Uso: ``python3 scripts/make_readme_images.py``
"""

from __future__ import annotations

import sys
from pathlib import Path
from xml.sax.saxutils import escape

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "src"))
from nexoplay.demo import demo_games  # noqa: E402
from nexoplay.models import SOURCE_LABELS  # noqa: E402

BG, PANEL, PANEL2 = "#0a0a0c", "#141419", "#1c1c23"
TEXT, MUTED, ACCENT, BORDER = "#f2f2f4", "#9a9aa6", "#e5323e", "#26262f"
W, H, SIDE = 1600, 900, 230
FONT = "Segoe UI, system-ui, sans-serif"


def text(x, y, s, size=17, fill=TEXT, weight=400, anchor="start", spacing=None):
    extra = f' letter-spacing="{spacing}"' if spacing else ""
    return (f'<text x="{x}" y="{y}" font-family="{FONT}" font-size="{size}" '
            f'font-weight="{weight}" fill="{fill}" text-anchor="{anchor}"{extra}>'
            f'{escape(s)}</text>')


def rect(x, y, w, h, fill, rx=14, stroke=None):
    s = f' stroke="{stroke}"' if stroke else ""
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fill}"{s}/>'


def sidebar(active, h=H):
    out = [rect(0, 0, SIDE, h, BG, rx=0),
           f'<line x1="{SIDE}" y1="0" x2="{SIDE}" y2="{h}" stroke="{BORDER}"/>',
           text(28, 62, "NEXO", 26, TEXT, 800, spacing=2),
           text(108, 62, "PLAY", 26, ACCENT, 800, spacing=2)]
    for i, item in enumerate(["Início", "Biblioteca", "Contas", "Ajustes"]):
        y = 120 + i * 52
        if item == active:
            out.append(rect(18, y - 30, SIDE - 36, 44, PANEL2, rx=10))
        out.append(text(32, y, item, 17, TEXT if item == active else MUTED))
    games = demo_games()
    installed = sum(1 for g in games if g.installed)
    out += [text(28, h - 96, f"{len(games)} jogos · {installed} instalados", 14, TEXT, 600),
            text(28, h - 66, "Direcional navega", 13, MUTED),
            text(28, h - 44, "A confirma · B volta", 13, MUTED)]
    return out


def card(x, y, w, game):
    cover_h = int(w * 1.5)
    initials = "".join(p[0] for p in game.title.split()[:2]).upper()
    badge = "Instalado" if game.installed else "Não instalado"
    badge_fill = "#2e7d4f" if game.installed else "#55555f"
    title = game.title if len(game.title) <= 23 else game.title[:22] + "…"
    return [
        rect(x, y, w, cover_h + 98, PANEL, stroke=BORDER),
        f'<defs><linearGradient id="g{x}{y}" x1="0" y1="0" x2="1" y2="1">'
        f'<stop offset="0" stop-color="#34344a"/><stop offset="1" stop-color="#1b1b26"/>'
        f'</linearGradient></defs>',
        f'<rect x="{x}" y="{y}" width="{w}" height="{cover_h}" rx="14" fill="url(#g{x}{y})"/>',
        rect(x, y, w, 6, ACCENT, rx=3),
        text(x + w // 2, y + cover_h // 2 + 16, initials, 44, "#6a6a80", 800, "middle"),
        text(x + 14, y + cover_h + 30, title, 15, TEXT, 600),
        text(x + 14, y + cover_h + 54, SOURCE_LABELS[game.source], 13, MUTED),
        rect(x + 14, y + cover_h + 62, 96, 20, badge_fill, rx=10),
        text(x + 62, y + cover_h + 76, badge, 11, "#ffffff", 600, "middle"),
    ]


def frame(active, body, h=H):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="{h}" '
            f'viewBox="0 0 {W} {h}" role="img">'
            f'<defs><radialGradient id="glow" cx="0.8" cy="-0.1" r="0.9">'
            f'<stop offset="0" stop-color="#2a0d11"/><stop offset="0.55" stop-color="{BG}"/>'
            f'</radialGradient></defs><rect width="{W}" height="{h}" fill="url(#glow)"/>'
            + "".join(sidebar(active, h)) + "".join(body) + "</svg>\n")


def home_svg():
    games = demo_games()
    x0 = SIDE + 40
    body = [rect(x0, 34, W - x0 - 40, 48, "#2a1416", stroke="#8f1620"),
            text(x0 + 16, 64, "Biblioteca de demonstração — conecte suas contas em Contas", 16),
            text(x0, 140, "Início", 34, TEXT, 700),
            text(x0, 196, "CONTINUAR JOGANDO", 15, MUTED, 600, spacing=2)]
    for i, game in enumerate([g for g in games if g.installed][:5]):
        body += card(x0 + i * 206, 216, 190, game)
    body.append(text(x0, 640, "SUAS FONTES", 15, MUTED, 600, spacing=2))
    for i, (source, label) in enumerate(SOURCE_LABELS.items()):
        total = sum(1 for g in games if g.source == source)
        inst = sum(1 for g in games if g.source == source and g.installed)
        x = x0 + i * 262
        body += [rect(x, 660, 246, 110, PANEL, stroke=BORDER),
                 text(x + 18, 700, label.replace(" e outros", ""), 16, TEXT, 600),
                 text(x + 18, 730, f"{total} jogos · {inst} instalados", 14, MUTED)]
    return frame("Início", body)


def biblioteca_svg():
    games = demo_games()
    x0 = SIDE + 40
    body = [text(x0, 76, "Biblioteca", 34, TEXT, 700),
            text(x0, 108, "Todos os jogos, de todas as fontes, instalados ou não.", 16, MUTED),
            rect(x0, 132, 420, 44, PANEL, rx=10, stroke=BORDER),
            text(x0 + 16, 160, "Buscar jogo…", 15, MUTED)]
    chips = ["Todas", "Steam", "Heroic", "Lutris", "Hydra", "ROMs", "Instalados"]
    x = x0 + 440
    for chip in chips:
        w = 26 + len(chip) * 9
        body += [rect(x, 132, w, 44, ACCENT if chip == "Todas" else PANEL2, rx=22, stroke=BORDER),
                 text(x + w // 2, 160, chip, 14, TEXT, 600, "middle")]
        x += w + 12
    for i, game in enumerate(games[:10]):
        col, row = i % 5, i // 5
        body += card(x0 + col * 262, 206 + row * 476, 246, game)
    return frame("Biblioteca", body, h=1180)


def main():
    out = Path(__file__).resolve().parent.parent / "docs" / "images"
    out.mkdir(parents=True, exist_ok=True)
    (out / "home.svg").write_text(home_svg(), encoding="utf-8")
    (out / "biblioteca.svg").write_text(biblioteca_svg(), encoding="utf-8")
    print(f"Imagens geradas em {out}")


if __name__ == "__main__":
    main()
