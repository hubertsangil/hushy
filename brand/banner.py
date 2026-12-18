"""Draws the README banner in both themes, from the real lockup and Geist.

    python brand/banner.py

Writes docs/media/banner-dark.svg and docs/media/banner-light.svg, and
docs/media/social-preview.svg (render it to a 1280 x 640 PNG to upload to GitHub). The README
shows the right one for the reader's theme.

The look follows the Hushy design system: the canvas, text and secondary text
colors of each theme in ui/tokens.css, Geist, and no gradients or shadows. The
logo is the horizontal lockup from brand/kit/svg, unchanged. Every letter is drawn
as a path, because GitHub does not load fonts for an image.

Needs Python with fontTools, uharfbuzz and brotli, and `npm install` (Geist comes
from node_modules).
"""

import io
import pathlib
import re

import uharfbuzz as hb
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.ttLib import TTFont

ROOT = pathlib.Path(__file__).resolve().parent.parent
FONT = ROOT / "node_modules" / "@fontsource-variable" / "geist" / "files" / "geist-latin-wght-normal.woff2"
KIT = ROOT / "brand" / "kit" / "svg"
OUT = ROOT / "docs" / "media"

WIDTH, HEIGHT = 1280, 320
PAD = 96  # left and right margin
LOCKUP_HEIGHT = 168  # the horizontal lockup: far above its 48 px minimum

LINES = ("Microphone setup", "made simple")
SUBLINE = "Built for Windows and macOS"  # in words only: no Windows or Apple logos

# --bg-canvas, --text-primary, --text-secondary and --border-subtle, from ui/tokens.css.
THEMES = {
    "dark": dict(canvas="#000000", text="#FFFFFF", secondary="#A3A3A3", border=None, divider="#1F1F1F", lockup="white"),
    "light": dict(canvas="#FFFFFF", text="#000000", secondary="#525252", border="#E5E5E5", divider="#E5E5E5", lockup="black"),
}


def font_at(weight):
    # HarfBuzz reads plain font data, not woff2: unpack it first.
    unpacked = TTFont(str(FONT))
    unpacked.flavor = None
    data = io.BytesIO()
    unpacked.save(data)
    face = hb.Face(hb.Blob(data.getvalue()))
    font = hb.Font(face)
    font.set_variations({"wght": weight})
    return font, face.upem


def text_path(text, size, weight, tracking_em=0.0):
    """The text as one group (starts at x = 0, baseline on y = 0) and its width."""
    font, upem = font_at(weight)
    buf = hb.Buffer()
    buf.add_str(text)
    buf.guess_segment_properties()
    hb.shape(font, buf, {"kern": True, "liga": True})
    scale = size / upem
    x, parts = 0.0, []
    for info, pos in zip(buf.glyph_infos, buf.glyph_positions):
        pen = SVGPathPen(None)
        font.draw_glyph_with_pen(info.codepoint, pen)
        d = pen.getCommands()
        if d:
            parts.append(
                f'<path transform="translate({x + pos.x_offset * scale:.2f} 0) scale({scale:.5f} {-scale:.5f})" d="{d}"/>'
            )
        x += pos.x_advance * scale + tracking_em * size
    width = x - tracking_em * size
    return f'<g>{"".join(parts)}</g>', width


def lockup(name):
    """The inside of a lockup file and its view box, untouched."""
    svg = (KIT / name).read_text(encoding="utf-8")
    box = re.search(r'viewBox="([^"]+)"', svg).group(1)
    inner = svg[svg.index(">") + 1 : svg.rindex("</svg>")]
    return box, inner


def banner(theme):
    c = THEMES[theme]
    box, inner = lockup(f"lockup-horizontal-{c['lockup']}.svg")
    _, _, vw, vh = (float(v) for v in box.split())
    lock_w = LOCKUP_HEIGHT * vw / vh
    stroke = f' stroke="{c["border"]}" stroke-width="1"' if c["border"] else ""
    inset = 0.5 if c["border"] else 0

    # Left: the lockup, centered in its half. Right: the slogan, then the platforms.
    lock_x = PAD
    divider_x = round(lock_x + lock_w + 64)
    text_x = divider_x + 64
    lines = ""
    for i, line in enumerate(LINES):
        path, _ = text_path(line, 44, 500, tracking_em=-0.02)  # tight from title size up, as in the app
        lines += f'<g transform="translate({text_x} {128 + i * 52})">{path}</g>'

    subline, _ = text_path(SUBLINE, 22, 400)
    row = f'<g transform="translate({text_x} 230)" fill="{c["secondary"]}">{subline}</g>'

    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" viewBox="0 0 {WIDTH} {HEIGHT}" role="img" aria-labelledby="t">
  <title id="t">Hushy. {" ".join(LINES)}. {SUBLINE}.</title>
  <rect x="{inset}" y="{inset}" width="{WIDTH - 2 * inset}" height="{HEIGHT - 2 * inset}" rx="12" fill="{c['canvas']}"{stroke}/>
  <svg x="{lock_x}" y="{(HEIGHT - LOCKUP_HEIGHT) / 2:.2f}" width="{lock_w:.2f}" height="{LOCKUP_HEIGHT}" viewBox="{box}" fill="{c['text']}">{inner}</svg>
  <rect x="{divider_x}" y="88" width="1" height="{HEIGHT - 176}" fill="{c['divider']}"/>
  <g fill="{c['text']}">{lines}</g>
  {row}
</svg>
"""


def social():
    """The 1280 x 640 image GitHub shows when the repository is shared (dark theme)."""
    c = THEMES["dark"]
    w, h, lock_h = 1280, 640, 190
    box, inner = lockup(f"lockup-horizontal-{c['lockup']}.svg")
    _, _, vw, vh = (float(v) for v in box.split())
    lock_w = lock_h * vw / vh
    slogan, sw = text_path(" ".join(LINES), 48, 500, tracking_em=-0.02)
    sub, bw = text_path(SUBLINE, 26, 400)
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" role="img" aria-labelledby="t">
  <title id="t">Hushy. {" ".join(LINES)}. {SUBLINE}.</title>
  <rect width="{w}" height="{h}" fill="{c['canvas']}"/>
  <svg x="{(w - lock_w) / 2:.2f}" y="150" width="{lock_w:.2f}" height="{lock_h}" viewBox="{box}" fill="{c['text']}">{inner}</svg>
  <g transform="translate({(w - sw) / 2:.2f} 438)" fill="{c['text']}">{slogan}</g>
  <g transform="translate({(w - bw) / 2:.2f} 492)" fill="{c['secondary']}">{sub}</g>
</svg>
"""


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for theme in THEMES:
        path = OUT / f"banner-{theme}.svg"
        path.write_text(banner(theme), encoding="utf-8")
        print(f"wrote {path.relative_to(ROOT)} ({path.stat().st_size // 1024} KB)")
    path = OUT / "social-preview.svg"
    path.write_text(social(), encoding="utf-8")
    print(f"wrote {path.relative_to(ROOT)} ({path.stat().st_size // 1024} KB)")


if __name__ == "__main__":
    main()
