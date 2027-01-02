#!/usr/bin/env python3
"""Gera as imagens do README (docs/images/*.svg).

As imagens reproduzem fielmente a interface atual do NexoPlay (cores do
``frontend/app.css`` — preto, vermelho para violeta —, estrutura de
console estilo Big Picture e os jogos da biblioteca de demonstração)
em SVG: texto puro, versionável e leve.

Uso: ``python3 scripts/make_readme_images.py``
"""

from __future__ import annotations

import sys
from pathlib import Path
from xml.sax.saxutils import escape

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "src"))
from nexoplay.demo import demo_games  # noqa: E402
from nexoplay.models import SOURCE_LABELS  # noqa: E402

BG, PANEL, PANEL2 = "#08080a", "#14141a", "#1e1e27"
TEXT, MUTED, ACCENT, VIOLET, BORDER = "#f2f2f4", "#a7a7b3", "#e5323e", "#7c3aed", "#2a2a35"
W, H, SIDE = 1600, 960, 230
FONT = "Segoe UI, system-ui, -apple-system, sans-serif"


def text(x, y, s, size=17, fill=TEXT, weight=400, anchor="start", spacing=None):
    extra = f' letter-spacing="{spacing}"' if spacing else ""
    return (f'<text x="{x}" y="{y}" font-family="{FONT}" font-size="{size}" '
            f'font-weight="{weight}" fill="{fill}" text-anchor="{anchor}"{extra}>'
            f'{escape(s)}</text>')


def rect(x, y, w, h, fill, rx=16, stroke=None, stroke_w=1, opacity=None):
    s = f' stroke="{stroke}" stroke-width="{stroke_w}"' if stroke else ""
    op = f' opacity="{opacity}"' if opacity is not None else ""
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fill}"{s}{op}/>'


def sidebar(active, h=H):
    out = [
        '<defs>'
        f'<linearGradient id="brandGrad" x1="0" y1="0" x2="1" y2="0">'
        f'<stop offset="0" stop-color="{ACCENT}"/><stop offset="1" stop-color="{VIOLET}"/>'
        f'</linearGradient>'
        f'<linearGradient id="sideActive" x1="0" y1="0" x2="1" y2="0">'
        f'<stop offset="0" stop-color="{ACCENT}" stop-opacity="0.28"/>'
        f'<stop offset="1" stop-color="{VIOLET}" stop-opacity="0.16"/>'
        f'</linearGradient>'
        f'<linearGradient id="heroGrad" x1="0" y1="0" x2="1" y2="1">'
        f'<stop offset="0" stop-color="#2b121a"/><stop offset="0.55" stop-color="#171122"/>'
        f'<stop offset="1" stop-color="#0c0c10"/>'
        f'</linearGradient>'
        f'<linearGradient id="coverGrad" x1="0" y1="0" x2="1" y2="1">'
        f'<stop offset="0" stop-color="#2b1620"/><stop offset="0.55" stop-color="#17121f"/>'
        f'<stop offset="1" stop-color="#101014"/>'
        f'</linearGradient>'
        '</defs>',
        rect(0, 0, SIDE, h, "#0d0d12", rx=0),
        f'<line x1="{SIDE}" y1="0" x2="{SIDE}" y2="{h}" stroke="{BORDER}"/>',
        rect(22, 28, 34, 34, "url(#brandGrad)", rx=8),
        text(39, 51, "N", 19, "#ffffff", 800, "middle"),
        text(66, 52, "NEXO", 22, TEXT, 800, spacing=3),
        text(142, 52, "PLAY", 22, "url(#brandGrad)", 800, spacing=3),
    ]
    for i, item in enumerate(["Biblioteca", "Downloads", "Contas", "Ajustes"]):
        y = 114 + i * 52
        if item == active:
            out.append(rect(18, y - 30, SIDE - 36, 44, "url(#sideActive)", rx=12))
            out.append(rect(18, y - 30, 4, 44, ACCENT, rx=2))
        out.append(text(34, y, item, 18, TEXT if item == active else MUTED, 650))

    games = demo_games()
    installed = sum(1 for g in games if g.installed)
    out += [
        text(24, h - 148, "12:50", 26, TEXT, 800, spacing=1),
        text(24, h - 122, f"{len(games)} jogos · {installed} instalados", 13, TEXT, 600),
    ]
    hints = [("A", "Confirmar"), ("B", "Voltar"), ("Y", "Filtros"), ("LB/RB", "Abas"), ("LT/RT", "Rolar"), ("Guide", "Casa")]
    for idx, (key, lbl) in enumerate(hints):
        col = idx % 2
        row = idx // 2
        hx = 24 + col * 98
        hy = h - 92 + row * 26
        kw = 14 + len(key) * 6
        out += [
            rect(hx, hy - 14, kw, 19, PANEL2, rx=6, stroke=BORDER),
            text(hx + kw // 2, hy, key, 11, TEXT, 700, "middle"),
            text(hx + kw + 5, hy, lbl, 11, MUTED, 400),
        ]
    return out


def card(x, y, w, game, focused=False):
    cover_h = int(w * 1.38)
    initials = "".join(p[0] for p in game.title.split()[:2]).upper()
    title = game.title if len(game.title) <= 21 else game.title[:20] + "…"
    if focused:
        title = "★ " + title if game.installed else title
    meta = SOURCE_LABELS[game.source].split(" ·")[0].upper()
    stroke = ACCENT if focused else BORDER
    sw = 2 if focused else 1
    op = None if game.installed else 0.55
    return [
        rect(x, y, w, cover_h + 78, PANEL, rx=18, stroke=stroke, stroke_w=sw),
        rect(x + 1, y + 1, w - 2, cover_h, "url(#coverGrad)", rx=16, opacity=op),
        text(x + w // 2, y + cover_h // 2 + 16, initials, 44, "#4a4358", 800, "middle"),
        text(x + 14, y + cover_h + 30, title, 15, TEXT, 650),
        text(x + 14, y + cover_h + 54, meta, 11, MUTED, 600, spacing=1),
    ]


def frame(active, body, h=H):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="{h}" '
            f'viewBox="0 0 {W} {h}" role="img">'
            f'<defs><radialGradient id="glow" cx="0.8" cy="-0.1" r="0.9">'
            f'<stop offset="0" stop-color="#2a0d16"/><stop offset="0.55" stop-color="{BG}"/>'
            f'</radialGradient></defs><rect width="{W}" height="{h}" fill="url(#glow)"/>'
            + "".join(sidebar(active, h)) + "".join(body) + "</svg>\n")


def home_svg():
    games = demo_games()
    installed = [g for g in games if g.installed]
    hero = installed[0]
    x0 = SIDE + 40
    body = [
        # Banner discreto de atualização
        rect(x0, 26, W - x0 - 40, 44, "#1e1222", rx=14, stroke=ACCENT),
        text(x0 + 18, 54, "Nova versão do NexoPlay disponível: 0.3.9-teste", 14, TEXT, 600),
        rect(W - 196, 34, 138, 28, PANEL2, rx=14, stroke=BORDER),
        text(W - 127, 53, "Ver atualização", 13, TEXT, 600, "middle"),
        # Hero
        rect(x0, 90, W - x0 - 40, 300, "url(#heroGrad)", rx=22, stroke=BORDER),
        text(x0 + 44, 156, "MAIS JOGADOS", 13, "#ff8a92", 800, spacing=3),
        text(x0 + 44, 218, hero.title, 48, TEXT, 800),
        text(x0 + 44, 254, f"{SOURCE_LABELS[hero.source]} · Instalado", 17, "#d6d6de"),
        rect(x0 + 44, 284, 132, 46, ACCENT, rx=12),
        text(x0 + 110, 313, "Jogar", 17, "#ffffff", 800, "middle"),
    ]
    # Acesso rápido
    quick = ["Biblioteca completa", "Downloads", "Contas", "Ajustes", "Filtros · Y"]
    qx = x0
    for label in quick:
        qw = 28 + len(label) * 8
        body += [
            rect(qx, 412, qw, 38, PANEL, rx=19, stroke=BORDER),
            text(qx + qw // 2, 436, label, 14, MUTED, 600, "middle"),
        ]
        qx += qw + 10
    # Prateleira Continuar jogando
    body.append(text(x0, 492, "CONTINUAR JOGANDO", 16, TEXT, 700, spacing=2))
    for i, game in enumerate(installed[:6]):
        body += card(x0 + i * 214, 514, 196, game, focused=(i == 0))
    # Prateleira Coleção
    body.append(text(x0, 910, "COLEÇÃO · FAVORITOS DE SOFÁ", 16, TEXT, 700, spacing=2))
    return frame("Biblioteca", body)


def biblioteca_svg():
    games = demo_games()
    x0 = SIDE + 40
    body = [
        text(x0, 74, "Biblioteca", 36, TEXT, 750),
        rect(x0, 102, 260, 44, PANEL, rx=10, stroke=BORDER),
        text(x0 + 16, 130, "Buscar jogo…", 15, MUTED),
    ]
    chips = ["★ Favoritos", "Recentes", "Instalados", "Steam", "Heroic", "Lutris", "Co-op", "Filtros · Y"]
    x = x0 + 276
    for chip in chips:
        w = 24 + len(chip) * 8
        active = chip == "Instalados"
        body += [
            rect(x, 102, w, 44, ACCENT if active else PANEL, rx=22, stroke=ACCENT if active else BORDER),
            text(x + w // 2, 130, chip, 14, "#ffffff" if active else MUTED, 600, "middle"),
        ]
        x += w + 10
    body.append(text(x0, 194, "TODOS OS JOGOS", 15, MUTED, 700, spacing=2))
    for i, game in enumerate(games[:10]):
        col, row = i % 5, i // 5
        body += card(x0 + col * 262, 218 + row * 430, 240, game, focused=(i == 1))
    return frame("Biblioteca", body, h=1100)


def main():
    out = Path(__file__).resolve().parent.parent / "docs" / "images"
    out.mkdir(parents=True, exist_ok=True)
    (out / "home.svg").write_text(home_svg(), encoding="utf-8")
    (out / "biblioteca.svg").write_text(biblioteca_svg(), encoding="utf-8")
    print(f"Imagens geradas em {out}")


if __name__ == "__main__":
    main()
