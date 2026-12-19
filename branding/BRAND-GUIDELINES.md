# ApplyMate Brand Guidelines

Source of truth: the official ApplyMate artwork supplied by the project owner
(blue-purple gradient rounded square, white A, cyan orbital swoosh, airplane,
briefcase, ApplyMate wordmark, cyan and gold accents).

## Logo families

| Family | File | Use |
|---|---|---|
| Full wordmark | `exports/applymate-logo-full.png` | Login, splash, installer welcome, docs |
| Full, transparent | `exports/applymate-logo-full-transparent.png` | UI on neutral backgrounds |
| Horizontal lockup | `exports/applymate-logo-horizontal.png` | Headers, email, wide layouts |
| Symbol only | `exports/applymate-icon-master.png` | Sidebar, favicon, app icon, taskbar |
| Light background | `exports/applymate-logo-light-background.png` | White cards, print |
| Dark background | `exports/applymate-logo-dark-background.png` | Navy surfaces |
| Monochrome white | `exports/applymate-logo-monochrome-white.png` | Single-color dark surfaces |
| Monochrome dark | `exports/applymate-logo-monochrome-dark.png` | Fax, stamps, one-color print |

## Color palette

| Token | Value | Usage |
|---|---|---|
| Deep Navy | `#07164F` | Dark backgrounds, PWA background |
| Royal Blue | `#123DB5` | Primary surface, PWA theme |
| Electric Blue | `#087BFF` | Interactive accents |
| Cyan | `#12D9F4` | Brand accent ("Mate"), highlights |
| Cyan text | `#12B8D9` | Cyan text on white (accessibility) |
| Purple | `#5914C8` | Gradient end |
| Gold | `#FFB21A` | Underline accent only |
| White | `#FFFFFF` | Wordmark "Apply", A mark |

Tokens live in `frontend/src/assets/brand.css`. Do not hardcode brand colors in
components; use the tokens or the branding components.

## Spacing and minimum sizes

- Clear space around the mark: at least 25% of the icon height on every side.
- Symbol minimum size: 16 px (favicon); 24 px for UI; use the full logo only
  at 120 px width or more.
- Never stretch, rotate, recolor, outline, or add effects to the mark.
- Never place the transparent logo on a busy photo; use the light/dark
  background variants.

## Windows icon usage

- `exports/applymate.ico` contains 16, 24, 32, 48, 64, 128 and 256 px entries.
- Tauri embeds it via `src-tauri/icons/applymate.ico` (`bundle.icon`).
- The installer embeds `installer/src/applymate.ico` (`Icon`, `MUI_ICON`,
  `MUI_UNICON`) and installs `ApplyMate.ico` for shortcuts.

## Frontend usage

Reusable components:
- `frontend/src/components/branding/ApplyMateIcon.vue` — symbol, any size.
- `frontend/src/components/branding/ApplyMateLogo.vue` — full lockup with
  `variant="light|dark"` and optional tagline.

Browser assets are served from `backend/public/branding/` and referenced by
`backend/resources/views/app.blade.php` and `manifest.webmanifest`.

## Asset inventory

`exports/` contains the full PNG ladder (16–1024), favicon and app ICO files,
Apple touch icon, Android/PWA icons, monochrome and background variants.
Regenerate with `python branding/generate_exports.py` (renders the SVG masters
in `source/` through the bundled Chromium).

## Correct / incorrect

- Correct: symbol on gradient square, cyan "Mate", gold underline, generous spacing.
- Incorrect: wordmark squeezed into a 16 px icon, logo on low-contrast background,
  altered colors, added symbols or misspelled wordmark.
