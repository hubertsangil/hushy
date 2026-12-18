"""Draws the installer art from the design system. Run: python brand/installer.py

Writes, from the real lockup, Geist and ui/tokens.css:
  src-tauri/windows/header.bmp       150 x 57   top right of the Windows installer pages
  src-tauri/windows/sidebar.bmp      164 x 314  Welcome and Finish pages of the Windows installer
  src-tauri/macos/dmg-background.png 1320 x 800 the DMG window, drawn for a 660 x 400 window at 2x

Needs Python with Pillow, Microsoft Edge, and `npm install` (Geist comes from node_modules).
"""
import os
import pathlib
import re
import subprocess
import tempfile
import time

from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parent.parent
SVG = ROOT / "brand" / "kit" / "svg"
FONT = ROOT / "node_modules" / "@fontsource-variable" / "geist" / "files" / "geist-latin-wght-normal.woff2"
TOKENS = ROOT / "ui" / "tokens.css"
EDGE = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"

# The DMG window in Finder points; its picture is drawn at 2x.
DMG = {"width": 660, "height": 400, "app": (170, 224), "applications": (490, 224)}


def svg(name, color="currentColor", height=None):
    """A brand drawing inline, recolored through CSS so the drawing itself is untouched."""
    text = (SVG / name).read_text(encoding="utf-8")
    text = text.replace('fill="#fff"', f'fill="{color}"').replace('color="#fff"', "").replace('fill="#000"', f'fill="{color}"')
    if height:
        text = text.replace("<svg ", f'<svg height="{height}" ', 1)
    return text


def page(body, width, height, theme):
    return f"""<!doctype html><html data-theme="{theme}"><head><meta charset="utf-8"><style>
@font-face {{ font-family: "Geist"; src: url("{FONT.as_uri()}") format("woff2"); font-weight: 100 900; }}
{TOKENS.read_text(encoding="utf-8")}
* {{ box-sizing: border-box; margin: 0; }}
html, body {{ width: {width}px; height: {height}px; overflow: hidden; background: var(--bg-canvas); color: var(--text-primary);
  font-family: var(--font-family-sans); -webkit-font-smoothing: antialiased; }}
svg {{ display: block; }}
{CSS}
</style></head><body>{body}</body></html>"""


CSS = """
.header { position: relative; width: 150px; height: 57px; }
.header svg { position: absolute; right: 12px; top: 17px; }

.sidebar { position: relative; width: 164px; height: 314px; }
.sidebar svg { position: absolute; left: 14px; top: 98px; }

.dmg { position: relative; width: 660px; height: 400px; }
.dmg .bar { position: absolute; inset: 0 0 auto 0; height: 57px; border-bottom: 1px solid var(--border-subtle); }
.dmg .bar svg { position: absolute; left: 24px; top: 14px; }
.dmg .words { position: absolute; top: 80px; left: 0; right: 0; text-align: center; }
.dmg .words h1 { font-size: var(--font-size-title); font-weight: var(--font-weight-medium); letter-spacing: var(--font-tracking-title); line-height: 1.25; }
.dmg .words p { margin-top: 4px; color: var(--text-secondary); font-size: var(--font-size-body); letter-spacing: var(--font-tracking-body); line-height: 1.45; }
.dmg .plinth { position: absolute; top: 148px; width: 176px; height: 192px; border-radius: var(--radius-lg); background: var(--bg-surface); }
.dmg .arrow { position: absolute; left: 310px; top: 204px; color: var(--text-secondary); }
"""

HEADER = f'<div class="header">{svg("lockup-horizontal-white.svg", height=22)}</div>'
SIDEBAR = f'<div class="sidebar">{svg("lockup-stacked-white.svg", height=118)}</div>'
ARROW = ('<svg class="arrow" width="40" height="40" viewBox="0 0 40 40" fill="none" stroke="currentColor" '
         'stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 20h27M23 10l10 10-10 10"/></svg>')
DMG_BODY = f"""<div class="dmg">
  <div class="bar">{svg("lockup-horizontal-white.svg", height=28)}</div>
  <div class="words"><h1>Drag Hushy to Applications</h1><p>Then open it. Hushy asks to use your microphone.</p></div>
  <div class="plinth" style="left:{DMG['app'][0] - 88}px"></div>
  <div class="plinth" style="left:{DMG['applications'][0] - 88}px"></div>
  {ARROW}
</div>"""


def render(html, width, height, scale):
    """Screenshot a page with headless Edge; the window is padded because Edge has a minimum size."""
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        source, shot = pathlib.Path(tmp) / "page.html", pathlib.Path(tmp) / "shot.png"
        source.write_text(html, encoding="utf-8")
        subprocess.run([EDGE, "--headless=new", f"--user-data-dir={tmp}/edge", "--disable-gpu", "--hide-scrollbars",
                        f"--force-device-scale-factor={scale}", "--default-background-color=000000FF",
                        f"--window-size={max(width, 800)},{max(height, 800)}", f"--screenshot={shot}", source.as_uri()],
                       check=True, capture_output=True)
        for _ in range(50):  # Edge can return before the screenshot is on disk.
            if shot.exists() and shot.stat().st_size > 0:
                break
            time.sleep(0.1)
        else:
            raise RuntimeError("Edge did not render the page")
        time.sleep(0.2)
        return Image.open(shot).convert("RGB").crop((0, 0, width * scale, height * scale)).copy()


def main():
    for needed in (EDGE, FONT):
        if not os.path.exists(needed):
            raise SystemExit(f"Missing {needed}")
    windows, macos = ROOT / "src-tauri" / "windows", ROOT / "src-tauri" / "macos"
    macos.mkdir(exist_ok=True)

    # The installer pages are white, so their header takes the light theme. The
    # sidebar is a dark canvas, as the app opens. Drawn at 4x and reduced for smooth edges.
    for name, body, w, h, theme in (("header", HEADER, 150, 57, "light"), ("sidebar", SIDEBAR, 164, 314, "dark")):
        big = render(page(body, w, h, theme), w, h, 4)
        big.resize((w, h), Image.LANCZOS).save(windows / f"{name}.bmp")
        print("wrote", windows / f"{name}.bmp")

    image = render(page(DMG_BODY, DMG["width"], DMG["height"], "dark"), DMG["width"], DMG["height"], 2)
    # 144 dpi makes Finder show the 2x picture at 660 x 400 points.
    image.save(macos / "dmg-background.png", dpi=(144, 144))
    print("wrote", macos / "dmg-background.png")


if __name__ == "__main__":
    main()
