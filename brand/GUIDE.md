# Hushy logo guide

The mark is a **mic mesh**: a hexagonal grille whose dots shrink from the centre outward, so sound is strong in the middle and fades to quiet.

## Which drawing to use

| Display size of the mark | Drawing | Dots |
| --- | --- | --- |
| 64 px and up | `full` | 37 |
| 32 to 63 px | `medium` | 19 |
| Under 32 px | `small` | 7 |

Never scale the `full` drawing below 64 px. The dots merge.

## Files

| Use | File |
| --- | --- |
| Windows app and installer | `kit/windows/hushy.ico` |
| macOS app | `kit/macos/hushy.icns` |
| Windows tray | `kit/tray/tray-white-*.png` (dark taskbar), `tray-black-*.png` (light taskbar) |
| macOS menu bar | `kit/tray/tray-black-*.png`, set as a template image |
| Website | `kit/web/` |
| README and documents | `kit/svg/lockup-horizontal-*.svg` |
| Narrow or square spaces | `kit/svg/lockup-stacked-*.svg` |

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
