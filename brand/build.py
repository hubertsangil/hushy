"""Builds the Hushy logo concepts and the concept sheet. Run: python build.py"""
import os
import pathlib
import subprocess

from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

ROOT = pathlib.Path(__file__).parent
FONT = TTFont(pathlib.Path.home() / "AppData/Local/Microsoft/Windows/Fonts/Geist-SemiBold.ttf")
EDGE = "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"


def wordmark(text, tracking=-0.055):
    """Geist outlines with tight tracking. Returns (path data, x0, y0, width, height)."""
    glyphs, cmap = FONT.getGlyphSet(), FONT.getBestCmap()
    upm = FONT["head"].unitsPerEm
    pen, bounds, x = SVGPathPen(glyphs), BoundsPen(glyphs), 0
    for ch in text:
        name = cmap[ord(ch)]
        for target in (pen, bounds):
            glyphs[name].draw(TransformPen(target, (1, 0, 0, -1, x, 0)))
        x += glyphs[name].width + tracking * upm
    x0, y0, x1, y1 = bounds.bounds
    return pen.getCommands(), x0, y0, x1 - x0, y1 - y0


def bar(cx, half, w=28):
    return f'<rect x="{cx - w / 2}" y="{128 - half}" width="{w}" height="{half * 2}" rx="{w / 2}"/>'


SYMBOLS = {
    # A: a wave that decays into a flat line.
    "a-settle": '<path fill="none" stroke="currentColor" stroke-width="26" stroke-linecap="round" '
                'stroke-linejoin="round" d="M30 128C40 104 46 56 64 56S90 200 108 200S134 84 152 84'
                'S171 128 190 128H228"/>',
    # B: an H built from meter bars; the noise on both sides is reduced to dots.
    "b-level-h": bar(32, 16, 32) + bar(80, 92, 32) + bar(176, 92, 32) + bar(224, 16, 32)
                 + '<rect x="80" y="114" width="96" height="28"/>',
    # C: a mic capsule whose grille gaps get thinner, then disappear.
    "c-filter": '<path fill-rule="evenodd" d="M128 24C161.1 24 188 50.9 188 84V172C188 205.1 161.1 232 128 232'
                'S68 205.1 68 172V84C68 50.9 94.9 24 128 24Z'
                'M68 76H188V100H68ZM68 124H188V140H68ZM68 162H188V173H68Z"/>',
}


def svg(body, box="0 0 256 256", color="#000", extra=""):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{box}" {extra} '
            f'fill="{color}" color="{color}">{body}</svg>')


def tile(body, fg="#fff", bg="#000"):
    return svg(f'<rect width="256" height="256" rx="57" fill="{bg}"/>'
               f'<g transform="translate(36 36) scale(.71875)">{body}</g>', color=fg)


def lockup(body, text, color="#000"):
    d, x0, y0, w, h = wordmark(text)
    scale = 150 / (-y0)  # ascender height = 150 units
    tx = 288 - x0 * scale
    total = 288 + w * scale + 24
    return svg(f'{body}<path transform="translate({tx:.1f} 203) scale({scale:.5f})" d="{d}"/>',
               f"0 0 {total:.0f} 256", color)


def word(text, color="#000"):
    d, x0, y0, w, h = wordmark(text)
    pad = 60
    return svg(f'<path d="{d}"/>', f"{x0 - pad:.0f} {y0 - pad:.0f} {w + 2 * pad:.0f} {h + 2 * pad:.0f}", color)


def main():
    out = ROOT / "concepts"
    out.mkdir(exist_ok=True)
    for name, body in SYMBOLS.items():
        (out / f"{name}.svg").write_text(svg(body), encoding="utf-8")
        (out / f"{name}-icon.svg").write_text(tile(body), encoding="utf-8")
        for text in ("hushy", "Hushy"):
            (out / f"{name}-{text}-lockup.svg").write_text(lockup(body, text), encoding="utf-8")
    for text, label in (("hushy", "lower"), ("Hushy", "title")):
        (out / f"wordmark-{label}.svg").write_text(word(text), encoding="utf-8")

    def img(markup, style):
        return f'<div style="{style}">{markup.replace("<svg ", "<svg style=" + chr(34) + "width:100%;height:100%;display:block" + chr(34) + " ", 1)}</div>'

    titles = {
        "a-settle": ("A  Settle", "Noise comes in, a flat quiet line goes out."),
        "b-level-h": ("B  Level H  (recommended)", "Meter bars make an H; the noise shrinks to dots."),
        "c-filter": ("C  Filter capsule", "A mic whose grille closes as the sound gets clean."),
    }
    cols = []
    for key, (title, note) in titles.items():
        body = SYMBOLS[key]
        sizes = "".join(img(tile(body), f"width:{s}px;height:{s}px") for s in (64, 32, 16))
        bare = "".join(img(svg(body), f"width:{s}px;height:{s}px") for s in (32, 16))
        cols.append(
            f'<div class="col"><h2>{title}</h2><p>{note}</p>'
            + img(svg(body), "width:200px;height:200px;margin:24px auto")
            + img(tile(body), "width:160px;height:160px;margin:0 auto 24px")
            + f'<div class="row">{sizes}{bare}</div>'
            + img(lockup(body, "hushy"), "height:56px;margin:28px 0 14px")
            + img(lockup(body, "Hushy"), "height:56px;margin:0 0 24px")
            + '<div class="dark">' + img(lockup(body, "hushy", "#fff"), "height:48px") + "</div></div>"
        )
    html = (
        '<!doctype html><meta charset="utf-8"><style>body{margin:0;padding:32px;background:#fff;'
        "font-family:Geist,sans-serif;letter-spacing:-.02em;width:1236px}"
        ".grid{display:flex;gap:24px}.col{width:396px;border:1px solid #e5e5e5;border-radius:12px;"
        "padding:20px;box-sizing:border-box}h2{margin:0;font-size:18px}p{margin:6px 0 0;color:#525252;font-size:13px}"
        ".row{display:flex;gap:16px;align-items:center;justify-content:center;height:64px}"
        ".dark{background:#000;border-radius:8px;padding:16px}</style>"
        f'<div class="grid">{"".join(cols)}</div>'
    )
    (ROOT / "preview.html").write_text(html, encoding="utf-8")
    subprocess.run([EDGE, "--headless=new", f"--user-data-dir={os.environ['TEMP']}/hushy-edge", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1",
                    "--window-size=1300,900", f"--screenshot={ROOT / 'concepts.png'}",
                    (ROOT / "preview.html").as_uri()], check=True, capture_output=True, timeout=90)


if __name__ == "__main__":
    main()
