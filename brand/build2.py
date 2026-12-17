"""Second batch of Hushy concepts. Reuses the helpers in build.py. Run: python build2.py"""
import math
import os
import subprocess

from build import EDGE, ROOT, lockup, svg, tile


def grille():
    """Mic mesh: dots shrink from the centre outwards, so the noise fades away."""
    out = []
    for row in range(-3, 4):
        for col in range(-4, 5):
            x, y = col * 34 + (17 if row % 2 else 0), row * 30
            dist = math.hypot(x, y)
            if dist < 106:
                out.append(f'<circle cx="{128 + x}" cy="{128 + y}" r="{17 - dist * 0.095:.1f}"/>')
    return "".join(out)


STROKE = 'fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"'

SYMBOLS = {
    "d-shh": '<path d="M22 124C46 112 56 82 78 82C86 82 91 88 96 90V122C72 119 46 119 22 124Z"/>'
             '<path d="M234 124C210 112 200 82 178 82C170 82 165 88 160 90V122C184 119 210 119 234 124Z"/>'
             '<path d="M28 138C50 134 74 134 96 136V184C68 182 46 164 28 138Z"/>'
             '<path d="M228 138C206 134 182 134 160 136V184C188 182 210 164 228 138Z"/>'
             '<rect x="109" y="24" width="38" height="208" rx="19"/>',
    "e-smooth": '<path d="M128 28A100 100 0 0 1 128 228L80 204L112 178L40 153L100 128L40 103L112 78L80 52Z"/>',
    "f-filter": f'<g {STROKE} stroke-width="24"><path d="M36 76L59 52L82 100L105 52L128 100L151 52L174 100L197 52L220 76"/>'
                '<path d="M36 144C59 122 82 122 105 144S151 166 174 144C189 130 205 128 220 136"/>'
                '<path d="M36 204H220"/></g>',
    "g-exhale": f'<path {STROKE} stroke-width="36" d="M62 40V212M62 144C62 112 86 94 114 94S164 114 164 148'
                'V176C164 200 180 212 204 212H214"/>',
    "h-mesh": grille(),
    "i-tail": f'<path {STROKE} stroke-width="30" d="M72 52V112C72 144 94 160 124 160S176 144 176 112V52'
              'M176 112V172C176 204 156 218 128 218C108 218 100 200 84 200S62 218 40 218H32"/>',
}

TITLES = {
    "d-shh": ("D  Shh", "A finger to the lips: the universal sign for hush."),
    "e-smooth": ("E  Smoothed", "A rough edge goes in, a clean round edge comes out."),
    "f-filter": ("F  Three stages", "A jagged signal is filtered down to silence."),
    "g-exhale": ("G  Exhale h", "A soft h that trails off into quiet."),
    "h-mesh": ("H  Mic mesh", "A grille whose dots fade towards the edge."),
    "i-tail": ("I  Quiet y", "The y from Hushy, its tail going from wave to flat."),
}


def img(markup, style):
    inner = markup.replace("<svg ", '<svg style="width:100%;height:100%;display:block" ', 1)
    return f'<div style="{style}">{inner}</div>'


def main():
    out = ROOT / "concepts"
    cards = []
    for key, (title, note) in TITLES.items():
        body = SYMBOLS[key]
        (out / f"{key}.svg").write_text(svg(body), encoding="utf-8")
        (out / f"{key}-icon.svg").write_text(tile(body), encoding="utf-8")
        for text in ("hushy", "Hushy"):
            (out / f"{key}-{text}-lockup.svg").write_text(lockup(body, text), encoding="utf-8")
        sizes = "".join(img(tile(body), f"width:{s}px;height:{s}px") for s in (64, 32, 16))
        cards.append(
            f'<div class="col"><h2>{title}</h2><p>{note}</p><div class="row top">'
            + img(svg(body), "width:150px;height:150px") + img(tile(body), "width:140px;height:140px")
            + f'</div><div class="row">{sizes}</div>'
            + img(lockup(body, "hushy"), "height:52px;margin:18px 0")
            + '<div class="dark">' + img(lockup(body, "Hushy", "#fff"), "height:44px") + "</div></div>"
        )
    html = (
        '<!doctype html><meta charset="utf-8"><style>body{margin:0;padding:32px;background:#fff;'
        "font-family:Geist,sans-serif;letter-spacing:-.02em;width:1236px}"
        ".grid{display:grid;grid-template-columns:repeat(3,396px);gap:24px}.col{border:1px solid #e5e5e5;"
        "border-radius:12px;padding:20px}h2{margin:0;font-size:18px}p{margin:6px 0 0;color:#525252;font-size:13px}"
        ".row{display:flex;gap:16px;align-items:center;justify-content:center;height:72px}.top{height:190px;gap:32px}"
        ".dark{background:#000;border-radius:8px;padding:14px}</style>"
        f'<div class="grid">{"".join(cards)}</div>'
    )
    (ROOT / "preview-2.html").write_text(html, encoding="utf-8")
    subprocess.run([EDGE, "--headless=new", f"--user-data-dir={os.environ['TEMP']}/hushy-edge", "--disable-gpu",
                    "--hide-scrollbars", "--force-device-scale-factor=1", "--window-size=1300,1110",
                    f"--screenshot={ROOT / 'concepts-2.png'}", (ROOT / "preview-2.html").as_uri()],
                   check=True, capture_output=True, timeout=90)


if __name__ == "__main__":
    main()
