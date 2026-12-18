"""Draws the README banner in both themes, from the real lockup and Geist.

    python brand/banner.py

Writes docs/media/banner-dark.svg and docs/media/banner-light.svg. The README
shows the right one for the reader's theme.

The look follows the Hushy design system: the canvas, text and secondary text
colors of each theme in ui/tokens.css, Geist, and no gradients or shadows. The
logo is the stacked lockup from brand/kit/svg, unchanged. Every letter is drawn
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

WIDTH, HEIGHT = 1280, 424
LOCKUP_HEIGHT = 150  # the stacked lockup: well over its 64 px minimum

HEADLINE = "Set up your microphone once."
SENTENCE = "Hushy cleans your voice and sends it to every app. No settings to repeat in each one."

# --bg-canvas, --text-primary, --text-secondary and --border-subtle, from ui/tokens.css.
THEMES = {
    "dark": dict(canvas="#000000", text="#FFFFFF", secondary="#A3A3A3", border=None, lockup="white"),
    "light": dict(canvas="#FFFFFF", text="#000000", secondary="#525252", border="#E5E5E5", lockup="black"),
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
    """The text as one path (centered on x = 0, baseline on y = 0) and its width."""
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
    return f'<g transform="translate({-width / 2:.2f} 0)">{"".join(parts)}</g>', width


def lockup(name):
    """The inside of a lockup file and its view box, untouched."""
    svg = (KIT / name).read_text(encoding="utf-8")
    box = re.search(r'viewBox="([^"]+)"', svg).group(1)
    inner = svg[svg.index(">") + 1 : svg.rindex("</svg>")]
    return box, inner


def banner(theme):
    c = THEMES[theme]
    box, inner = lockup(f"lockup-stacked-{c['lockup']}.svg")
    _, _, vw, vh = (float(v) for v in box.split())
    lock_w = LOCKUP_HEIGHT * vw / vh
    headline, _ = text_path(HEADLINE, 52, 500, tracking_em=-0.02)  # tight from title size up, as in the app
    sentence, _ = text_path(SENTENCE, 22, 400)
    stroke = f' stroke="{c["border"]}" stroke-width="1"' if c["border"] else ""
    inset = 0.5 if c["border"] else 0
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" viewBox="0 0 {WIDTH} {HEIGHT}" role="img" aria-labelledby="t">
  <title id="t">Hushy. {HEADLINE} {SENTENCE}</title>
  <rect x="{inset}" y="{inset}" width="{WIDTH - 2 * inset}" height="{HEIGHT - 2 * inset}" rx="12" fill="{c['canvas']}"{stroke}/>
  <svg x="{(WIDTH - lock_w) / 2:.2f}" y="64" width="{lock_w:.2f}" height="{LOCKUP_HEIGHT}" viewBox="{box}" fill="{c['text']}">{inner}</svg>
  <g transform="translate({WIDTH / 2} 300)" fill="{c['text']}">{headline}</g>
  <g transform="translate({WIDTH / 2} 352)" fill="{c['secondary']}">{sentence}</g>
</svg>
"""


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for theme in THEMES:
        path = OUT / f"banner-{theme}.svg"
        path.write_text(banner(theme), encoding="utf-8")
        print(f"wrote {path.relative_to(ROOT)} ({path.stat().st_size // 1024} KB)")


if __name__ == "__main__":
    main()
