"""Exports the Hushy logo kit (concept H, mic mesh) into kit/. Run: python kit.py

`python kit.py tray` exports only the tray and menu bar icons, which needs Pillow alone."""
import math
import os
import pathlib
import subprocess
import sys
import time

from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).parent
KIT = ROOT / "kit"
TRAY_SIZES = (16, 20, 24, 32, 44)


def lattice(rings, pitch, radius_at):
    """Hexagonal dot grid around (128, 128); dots shrink with distance from the centre."""
    dots = []
    for q in range(-rings, rings + 1):
        for r in range(-rings, rings + 1):
            if abs(q + r) <= rings:
                x, y = pitch * (q + r / 2), pitch * r * math.sqrt(3) / 2
                dots.append((round(128 + x, 2), round(128 + y, 2), round(radius_at(math.hypot(x, y)), 2)))
    return dots


# The mark is always the full 37 dots, at every size and in every place (app icon,
# tray, favicon, title bar), so it never changes shape. The medium and small
# drawings stay in kit/svg for reference only; nothing uses them.
CUTS = {
    "full": lattice(3, 34, lambda d: 16 - d * 0.09),     # 37 dots
    "medium": lattice(2, 50, lambda d: 22 - d * 0.085),  # 19 dots, unused
    "small": lattice(1, 84, lambda d: 36 if d == 0 else 30),  # 7 dots, unused
}


def cut_for(px):
    return "full"


def circles(dots):
    return "".join(f'<circle cx="{x}" cy="{y}" r="{r}"/>' for x, y, r in dots)


def icon(px, fg="white", bg="black", inset=0.0):
    """Raster icon. inset is the empty border around the tile, as a share of the canvas."""
    s = px * 8
    image = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    tile = s * (1 - 2 * inset)
    mark = tile * (0.72 if px >= 64 else 0.82) if bg else tile
    if bg:
        draw.rounded_rectangle([s * inset, s * inset, s - s * inset - 1, s - s * inset - 1], tile * 0.224, fill=bg)
    k, o = mark / 256, (s - mark) / 2
    # A bare glyph is enlarged so the dots fill the box.
    zoom = 1 if bg else 1.1
    for x, y, r in CUTS[cut_for(px)]:
        cx, cy, cr = (128 + (x - 128) * zoom) * k + o, (128 + (y - 128) * zoom) * k + o, r * zoom * k
        draw.ellipse([cx - cr, cy - cr, cx + cr, cy + cr], fill=fg)
    return image.resize((px, px), Image.LANCZOS)


def tray_icon(px, state, fg):
    """The bare glyph for the tray, in one of its states (screens/tray-icons.png):
    on, muted (a slash with a gap around it), bypass (dots drawn as rings) or
    error (a `!` badge with a gap around it, bottom right). Shape alone tells the
    states apart, so they work in one color and as macOS template images."""
    s = px * 8
    mask = Image.new("L", (s, s), 0)
    draw = ImageDraw.Draw(mask)
    k, zoom = s / 256, 1.1
    # The same cut as the on icon of this size, as in icon().
    for x, y, r in CUTS[cut_for(px)]:
        cx, cy, cr = (128 + (x - 128) * zoom) * k, (128 + (y - 128) * zoom) * k, r * zoom * k
        box = [cx - cr, cy - cr, cx + cr, cy + cr]
        if state == "bypass":
            # At least 1 px, and thin enough to leave the ring open.
            draw.ellipse(box, outline=255, width=round(max(8, cr * 0.3)))
        else:
            draw.ellipse(box, fill=255)

    def stroke(a, b, width, value):
        draw.line([a, b], fill=value, width=round(width))
        for cx, cy in (a, b):
            draw.ellipse([cx - width / 2, cy - width / 2, cx + width / 2, cy + width / 2], fill=value)

    if state == "muted":
        a, b = (s * 0.1, s * 0.9), (s * 0.9, s * 0.1)
        line = max(1.4, px * 0.09) * 8
        gap = max(1.0, px * 0.06) * 8
        stroke(a, b, line + 2 * gap, 0)
        stroke(a, b, line, 255)
    elif state == "error":
        cx = cy = s * 0.76
        r = s * 0.24
        gap = max(1.0, px * 0.06) * 8
        draw.ellipse([cx - r - gap, cy - r - gap, cx + r + gap, cy + r + gap], fill=0)
        draw.ellipse([cx - r, cy - r, cx + r, cy + r], fill=255)
        bar = max(1.0, px * 0.07) * 8
        stroke((cx, cy - r * 0.5), (cx, cy + r * 0.08), bar, 0)
        dot = bar * 0.6
        draw.ellipse([cx - dot, cy + r * 0.48 - dot, cx + dot, cy + r * 0.48 + dot], fill=0)
    image = Image.new("RGBA", (s, s), fg)
    image.putalpha(mask)
    return image.resize((px, px), Image.LANCZOS)


def tray():
    """Tray and menu bar: bare glyph. Black files are macOS template images. The
    on state keeps the kit's first names; the others add the state's name."""
    folder = KIT / "tray"
    folder.mkdir(parents=True, exist_ok=True)
    for s in TRAY_SIZES:
        for color in ("black", "white"):
            icon(s, fg=color, bg=None).save(folder / f"tray-{color}-{s}.png")
            for state in ("muted", "bypass", "error"):
                tray_icon(s, state, color).save(folder / f"tray-{color}-{state}-{s}.png")
    tray_proof()


def tray_proof():
    """The four states at real size on both taskbars, and enlarged, to set beside tray-icons.png."""
    states = ("on", "muted", "bypass", "error")
    name = lambda color, state, s: f"tray-{color}-{s}.png" if state == "on" else f"tray-{color}-{state}-{s}.png"
    sheet = Image.new("RGB", (1000, 520), "black")
    draw = ImageDraw.Draw(sheet)
    draw.rectangle([0, 260, 1000, 520], fill="white")
    for y0, color in ((0, "white"), (260, "black")):
        for i, state in enumerate(states):
            x = 40 + i * 240
            zoomed = Image.open(KIT / "tray" / name(color, state, 16)).resize((128, 128), Image.NEAREST)
            sheet.paste(zoomed, (x, y0 + 20), zoomed)
            sx = x
            for s in TRAY_SIZES:
                glyph = Image.open(KIT / "tray" / name(color, state, s))
                sheet.paste(glyph, (sx, y0 + 170), glyph)
                sx += s + 10
            draw.text((x, y0 + 230), f"{state}: 16 px enlarged, then 16-44 px", fill=color)
    sheet.save(ROOT / "tray-proof.png")


def horizontal(text, color):
    d, x0, y0, w, _ = wordmark(text)
    k = 150 / -y0
    total = 288 + w * k + 8
    return svg(f'<g transform="translate(-11 0)">{circles(CUTS["full"])}</g>'
               f'<path transform="translate({276 - x0 * k:.1f} 203) scale({k:.5f})" d="{d}"/>',
               f"0 0 {total - 11:.0f} 256", color)


def stacked(text, color):
    d, x0, y0, w, h = wordmark(text)
    k = 120 / -y0
    width = max(w * k, 256) + 32
    return svg(f'<g transform="translate({width / 2 - 128:.1f} 0)">{circles(CUTS["full"])}</g>'
               f'<path transform="translate({(width - w * k) / 2 - x0 * k:.1f} 370) scale({k:.5f})" d="{d}"/>',
               f"0 0 {width:.0f} {370 + (y0 + h) * k + 16:.0f}", color)


def word_only(text, color):
    d, x0, y0, w, h = wordmark(text)
    return svg(f'<path d="{d}"/>', f"{x0:.0f} {y0:.0f} {w:.0f} {h:.0f}", color)


def raster(source, target, height):
    """Render an SVG file to a transparent PNG with headless Edge."""
    box = source.read_text(encoding="utf-8").split('viewBox="')[1].split('"')[0].split()
    width = round(height * float(box[2]) / float(box[3]))
    page = KIT / "_render.html"
    target.unlink(missing_ok=True)
    page.write_text(f'<body style="margin:0"><img src="{source.as_uri()}" width="{width}" height="{height}" '
                    'style="display:block">', encoding="utf-8")
    subprocess.run([EDGE, "--headless=new", f"--user-data-dir={os.environ['TEMP']}/hushy-edge", "--disable-gpu",
                    "--hide-scrollbars", "--force-device-scale-factor=1", "--default-background-color=00000000",
                    f"--window-size={max(width, 600)},{max(height, 600)}", f"--screenshot={target}", page.as_uri()],
                   check=True, capture_output=True, timeout=90)
    # Edge can return before the screenshot is on disk.
    for _ in range(100):
        try:
            with Image.open(target) as shot:
                shot.load()
                cropped = shot.crop((0, 0, width, height))
            break
        except (FileNotFoundError, OSError, SyntaxError):
            time.sleep(0.2)
    else:
        raise RuntimeError(f"Edge did not render {source.name}")
    cropped.save(target)
    page.unlink()


def main():
    global EDGE, svg, wordmark
    # Imported here, as it needs fontTools and Geist, which the tray icons do not.
    from build import EDGE, svg, wordmark

    folders = {n: KIT / n for n in ("svg", "png", "windows", "macos", "tray", "web")}
    for folder in folders.values():
        folder.mkdir(parents=True, exist_ok=True)
    out = folders["svg"]

    for name, dots in CUTS.items():
        for color, hexa in (("black", "#000"), ("white", "#fff")):
            (out / f"symbol-{name}-{color}.svg").write_text(svg(circles(dots), color=hexa), encoding="utf-8")
    for color, hexa in (("black", "#000"), ("white", "#fff")):
        for suffix, text in (("", "hushy"), ("-titlecase", "Hushy")):
            (out / f"lockup-horizontal{suffix}-{color}.svg").write_text(horizontal(text, hexa), encoding="utf-8")
            (out / f"lockup-stacked{suffix}-{color}.svg").write_text(stacked(text, hexa), encoding="utf-8")
            (out / f"wordmark{suffix}-{color}.svg").write_text(word_only(text, hexa), encoding="utf-8")
        for layout, height in (("horizontal", 256), ("stacked", 800)):
            raster(out / f"lockup-{layout}-{color}.svg", folders["png"] / f"lockup-{layout}-{color}.png", height)

    # Windows: one .ico holding the right cut for each size.
    sizes = [256, 128, 64, 48, 32, 24, 20, 16]
    images = [icon(s) for s in sizes]
    images[0].save(folders["windows"] / "hushy.ico", sizes=[(s, s) for s in sizes], append_images=images[1:])
    for s, image in zip(sizes, images):
        image.save(folders["windows"] / f"icon-{s}.png")

    # macOS: the tile sits inside a margin, as in Apple's 1024 px icon grid (824 px tile).
    mac = [icon(s, inset=100 / 1024) for s in (1024, 512, 256, 128, 64, 32, 16)]
    mac[0].save(folders["macos"] / "hushy.icns", append_images=mac[1:])
    mac[0].save(folders["macos"] / "icon-1024.png")

    tray()

    tile = (f'<rect width="256" height="256" rx="57" fill="#000"/>'
            f'<g transform="translate(23 23) scale(.82)" fill="#fff">{circles(CUTS["full"])}</g>')
    (folders["web"] / "favicon.svg").write_text(svg(tile), encoding="utf-8")
    icon(180).save(folders["web"] / "apple-touch-icon.png")
    favicons = [icon(48), icon(32), icon(16)]
    favicons[0].save(folders["web"] / "favicon.ico", sizes=[(48, 48), (32, 32), (16, 16)], append_images=favicons[1:])

    proof()


def proof():
    """One image to check the kit: real sizes, both backgrounds, and a zoom of the small cuts."""
    sheet = Image.new("RGB", (1200, 900), "white")
    draw = ImageDraw.Draw(sheet)
    draw.rectangle([600, 0, 1200, 430], fill="black")
    for x0, color in ((0, "black"), (600, "white")):
        lock = Image.open(KIT / "png" / f"lockup-horizontal-{color}.png").convert("RGBA")
        lock.thumbnail((520, 150))
        sheet.paste(lock, (x0 + 40, 40), lock)
        x = x0 + 40
        for s in (44, 32, 24, 20, 16):
            glyph = Image.open(KIT / "tray" / f"tray-{color}-{s}.png")
            sheet.paste(glyph, (x, 240), glyph)
            x += s + 28
        x = x0 + 40
        for s in (128, 64, 48, 32, 16):
            app = Image.open(KIT / "windows" / f"icon-{s}.png")
            sheet.paste(app, (x, 290), app)
            x += s + 28
    x = 40
    for s in (64, 32, 24, 16):
        zoomed = Image.open(KIT / "windows" / f"icon-{s}.png").resize((256, 256), Image.NEAREST)
        sheet.paste(zoomed, (x, 460), zoomed)
        draw.text((x, 724), f"{s} px, enlarged", fill="black")
        x += 290
    stack = Image.open(KIT / "png" / "lockup-stacked-black.png").convert("RGBA")
    stack.thumbnail((200, 150))
    sheet.paste(stack, (40, 748), stack)
    mac = Image.open(KIT / "macos" / "icon-1024.png").resize((150, 150), Image.LANCZOS)
    sheet.paste(mac, (300, 748), mac)
    sheet.save(ROOT / "kit-proof.png")


if __name__ == "__main__":
    tray() if sys.argv[1:] == ["tray"] else main()
