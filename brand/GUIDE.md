# Hushy logo guide

The mark is a **mic mesh**: a hexagonal grille whose dots shrink from the centre outward, so sound is strong in the middle and fades to quiet.

## Which drawing to use

Always the `full` drawing (37 dots), at every size and in every place: app icon, tray, favicon, title bar, popup. The mark never changes shape. At 16 to 24 px (the tray) the dots blur into a textured disc; that is accepted so the logo stays the same everywhere. `symbol-medium-*` and `symbol-small-*` (19 and 7 dots) stay in `kit/svg` for reference only. Nothing uses them.

## Files

| Use | File |
| --- | --- |
| Windows app and installer | `kit/windows/hushy.ico` |
| macOS app | `kit/macos/hushy.icns` |
| Windows tray | `kit/tray/tray-white-*.png` (dark taskbar), `tray-black-*.png` (light taskbar) |
| macOS menu bar | `kit/tray/tray-black-*.png`, set as a template image |
| Website | `kit/web/` |
| README and documents | `kit/svg/lockup-horizontal-*.svg` |
| README banner | `docs/media/banner-dark.svg`, `banner-light.svg` (`python banner.py`; needs fontTools, uharfbuzz, brotli and Geist) |
| Narrow or square spaces | `kit/svg/lockup-stacked-*.svg` |

## Motion

`motion/` holds the animated logo as Lottie JSON: `hushy-wave-*` is the one the app shows at start (see `.claude/skills/hushy-design`), `hushy-splash-*` (Hush) and `hushy-echo-*` (Echo) are alternatives for marketing. `-white` is for dark backgrounds, `-black` for light. Rebuild with `node motion/build-lottie.mjs`; it reads `kit/svg/lockup-horizontal-white.svg`, so the mark and wordmark stay the real drawing. Play it with lottie-web (SVG renderer); all of them end on the exact lockup.

## Rules

- **Color:** black on light backgrounds, white on dark backgrounds. No other colors, gradients or shadows.
- **Wordmark:** lowercase `hushy`, Geist SemiBold, tracking -5.5%. It is converted to paths, so do not retype it. A title-case version is supplied for places that need it.
- **Clear space:** keep a margin around a lockup of at least one quarter of the mark's height.
- **Minimum size:** horizontal lockup 20 px high; stacked lockup 64 px high.
- **Do not** stretch, rotate, outline or recolor the mark, or change the dot sizes.

## Rebuild

Run `python kit.py` in this folder. It needs Python with Pillow and fontTools, Geist installed, and Microsoft Edge.

## Before publishing

No trademark or similar-logo search has been done. Dot-grid marks are common, so do a reverse image search and a trademark database search first.

Geist is licensed under the SIL Open Font License.
