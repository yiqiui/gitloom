#!/usr/bin/env python3
"""Generate GitLoom's brand artwork from one canonical geometry.

The mark is a clean two-colour woven Git line: a blue main trunk with simple
station dots and a coral-orange branch arc joining it, tipped by a single orange
Git diamond. Two lines, two colours, generous fill — no multi-colour spaghetti,
no ringed donut stations.

Outputs:
  * assets/logo.svg          — README / About / docs (dark tile)
  * assets/logo-mark.svg     — transparent-background mark for light READMEs
  * app/assets/icon.ico      — Windows executable, title bar and installer
  * app/assets/icon.png      — 512px icon preview / package icon
  * app/src/icon_art.rs      — in-app 24x24 brand glyph (spliced by marker)

Run with the bundled DSH Python (Pillow required).
"""

from __future__ import annotations

from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
S = 1024  # supersampling canvas
U = S / 24.0  # one normalized design unit

SLATE_TOP = (31, 43, 61, 255)
SLATE_BOT = (19, 28, 41, 255)
BLUE = "#3B8BFF"
ORANGE = "#F0563A"

# Canonical coordinates on the 24x24 grid.
TRUNK_X = 7.5
TOP_Y = 4.2
BOT_Y = 19.8
JOIN_Y = 15.6
ARC_C1 = (7.5, 10.8)
ARC_C2 = (16.5, 12.4)
TIP_X = 16.5
TIP_JOIN_Y = 8.1
DIA_CY = 5.8
DIA_R = 2.35
STROKE_W = 2.3


def p(x: float, y: float) -> tuple[float, float]:
    return (x * U, y * U)


def rgb(h: str) -> tuple[int, int, int, int]:
    h = h.lstrip("#")
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), 255)


def cubic_points(c0, c1, c2, c3, n: int = 48):
    pts = []
    for i in range(n + 1):
        t = i / n
        mt = 1 - t
        pts.append(
            (
                mt ** 3 * c0[0] + 3 * mt * mt * t * c1[0] + 3 * mt * t * t * c2[0] + t ** 3 * c3[0],
                mt ** 3 * c0[1] + 3 * mt * mt * t * c1[1] + 3 * mt * t * t * c2[1] + t ** 3 * c3[1],
            )
        )
    return pts


def draw_stroke(d: ImageDraw.ImageDraw, points: list[tuple[float, float]], width: float, color: str) -> None:
    w = width * U
    pts = [p(x, y) for x, y in points]
    for a, b in zip(pts, pts[1:]):
        d.line((a, b), fill=rgb(color), width=int(round(w)))
    for x, y in pts:
        d.ellipse((x - w / 2, y - w / 2, x + w / 2, y + w / 2), fill=rgb(color))


def draw_circle(d: ImageDraw.ImageDraw, x: float, y: float, r: float, color: str) -> None:
    cx, cy = p(x, y)
    rr = r * U
    d.ellipse((cx - rr, cy - rr, cx + rr, cy + rr), fill=rgb(color))


def draw_diamond(d: ImageDraw.ImageDraw, cx: float, cy: float, r: float, corner: float) -> None:
    pts = [p(cx, cy - r), p(cx + r, cy), p(cx, cy + r), p(cx - r, cy)]
    col = rgb(ORANGE)
    d.polygon(pts, fill=col)
    c = corner * U
    for x, y in pts:
        d.ellipse((x - c, y - c, x + c, y + c), fill=col)


def arc_points() -> list[tuple[float, float]]:
    return cubic_points((TRUNK_X, JOIN_Y), ARC_C1, ARC_C2, (TIP_X, TIP_JOIN_Y))


def draw_mark(d: ImageDraw.ImageDraw) -> None:
    # Draw the orange branch arc first, then the blue trunk over the junction
    # so the trunk reads continuously, with a blue junction dot on top.
    draw_stroke(d, arc_points(), STROKE_W, ORANGE)
    draw_stroke(d, [(TRUNK_X, TOP_Y), (TRUNK_X, BOT_Y)], STROKE_W, BLUE)
    draw_circle(d, TRUNK_X, TOP_Y, 1.52, BLUE)
    draw_circle(d, TRUNK_X, BOT_Y, 1.52, BLUE)
    draw_circle(d, TRUNK_X, JOIN_Y, 1.52, BLUE)
    draw_diamond(d, TIP_X, DIA_CY, DIA_R, 0.2)


def draw_tile_icon(d: ImageDraw.ImageDraw) -> None:
    # Subtle vertical slate gradient on a full-bleed rounded square.
    mask = Image.new("L", (S, S), 0)
    md = ImageDraw.Draw(mask)
    md.rounded_rectangle((26, 26, S - 26, S - 26), radius=int(5.4 * U), fill=255)
    grad = Image.new("RGBA", (S, S))
    gd = ImageDraw.Draw(grad)
    for y in range(S):
        t = y / (S - 1)
        col = tuple(int(SLATE_TOP[i] + (SLATE_BOT[i] - SLATE_TOP[i]) * t) for i in range(4))
        gd.line((0, y, S, y), fill=col)
    d._image.paste(grad, (0, 0), mask)
    draw_mark(d)


def brand_svg(background_tile: bool) -> str:
    bg = ""
    if background_tile:
        bg = """  <defs>
    <linearGradient id="tile" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#1F2B3D"/><stop offset="1" stop-color="#131C29"/>
    </linearGradient>
  </defs>
  <rect x="0.61" y="0.61" width="22.78" height="22.78" rx="5.4" fill="url(#tile)"/>
"""
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="256" height="256">
{bg}  <g fill="none" stroke-linecap="round" stroke-linejoin="round">
    <path d="M{TRUNK_X} {JOIN_Y}C{ARC_C1[0]} {ARC_C1[1]} {ARC_C2[0]} {ARC_C2[1]} {TIP_X} {TIP_JOIN_Y}" stroke="{ORANGE}" stroke-width="{STROKE_W}"/>
    <path d="M{TRUNK_X} {TOP_Y}V{BOT_Y}" stroke="{BLUE}" stroke-width="{STROKE_W}"/>
  </g>
  <circle cx="{TRUNK_X}" cy="{TOP_Y}" r="1.52" fill="{BLUE}"/>
  <circle cx="{TRUNK_X}" cy="{BOT_Y}" r="1.52" fill="{BLUE}"/>
  <circle cx="{TRUNK_X}" cy="{JOIN_Y}" r="1.52" fill="{BLUE}"/>
  <path d="M{TIP_X} {DIA_CY - DIA_R:.2f} {TIP_X + DIA_R:.2f} {DIA_CY} {TIP_X} {DIA_CY + DIA_R:.2f} {TIP_X - DIA_R:.2f} {DIA_CY}Z" fill="{ORANGE}" stroke="{ORANGE}" stroke-width="0.4" stroke-linejoin="round"/>
</svg>
'''


def update_icon_art_rs() -> None:
    path = ROOT / "app" / "src" / "icon_art.rs"
    text = path.read_text(encoding="utf-8")
    marker = "Self::Git => br##\"<svg"
    start = text.index(marker)
    end = text.index('</svg>"##,', start) + len('</svg>"##,')
    svg = brand_svg(False).replace('width="256" height="256"', "").strip()
    svg_oneline = svg
    replacement = f'Self::Git => br##"{svg_oneline}"##,'
    path.write_text(text[:start] + replacement + text[end:], encoding="utf-8")


def main() -> None:
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    draw_tile_icon(ImageDraw.Draw(im))
    (ROOT / "app" / "assets").mkdir(parents=True, exist_ok=True)
    (ROOT / ".tmp").mkdir(parents=True, exist_ok=True)
    im.resize((512, 512), Image.Resampling.LANCZOS).save(ROOT / "app" / "assets" / "icon.png")
    ico = ROOT / "app" / "assets" / "icon.ico"
    im.save(
        ico, format="ICO", sizes=[(s, s) for s in (16, 20, 24, 32, 40, 48, 64, 128, 256)]
    )
    (ROOT / "assets").mkdir(exist_ok=True)
    (ROOT / "assets" / "logo.svg").write_text(brand_svg(True), encoding="utf-8")
    (ROOT / "assets" / "logo-mark.svg").write_text(brand_svg(False), encoding="utf-8")
    update_icon_art_rs()

    # Contact sheet for visual verification: dark & light backgrounds, many sizes.
    sheet = Image.new("RGBA", (980, 420), (232, 236, 242, 255))
    left = Image.new("RGBA", (480, 420), (27, 32, 39, 255))
    sheet.paste(left, (0, 0))
    sd = ImageDraw.Draw(sheet)
    big = im.resize((180, 180), Image.Resampling.LANCZOS)
    sheet.paste(big, (40, 24), big)
    sheet.paste(big, (530, 24), big)
    y = 230
    for sz in (64, 48, 32, 24, 16):
        sm = im.resize((sz, sz), Image.Resampling.LANCZOS)
        x = 36
        for _ in range(4):
            sheet.paste(sm, (x, y + (64 - sz) // 2), sm)
            x += sz + 18
        # transparent mark on light/dark without tile for in-app preview
        im2 = Image.new("RGBA", (S, S), (0, 0, 0, 0))
        draw_mark(ImageDraw.Draw(im2))
        m2 = im2.resize((sz, sz), Image.Resampling.LANCZOS)
        x = 530
        for _ in range(4):
            sheet.paste(m2, (x, y + (64 - sz) // 2), m2)
            x += sz + 18
        y += 34
    sheet.convert("RGB").save(ROOT / ".tmp" / "brand-preview.png")
    print(f"wrote {ico} ({ico.stat().st_size} bytes), logo.svg and updated icon_art.rs")


if __name__ == "__main__":
    main()
