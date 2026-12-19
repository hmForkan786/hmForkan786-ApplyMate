# ApplyMate Priority 8.5 — Branding Integration & Windows Icon Verification

**Date:** 2026-12-07
**Verdict:** **PARTIAL**
**Source HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` · staged 0 · index unchanged

## 1. Source artwork

The official ApplyMate logo supplied by the owner: blue-purple gradient rounded square, white A, cyan orbital swoosh, airplane, briefcase, ApplyMate wordmark (white "Apply", cyan "Mate"), gold underline. It was supplied in-conversation, so the brand masters were reconstructed faithfully as scalable SVG (`branding/source/applymate-icon.svg`, `applymate-logo.svg`) preserving the concept, palette and proportions rather than embedding an unrelated generic mark.

## 2. Generated assets (24 files, `branding/exports/`)

Full logo (opaque, transparent, light/dark background, horizontal, monochrome white/dark), symbol master/transparent, PNG ladder 16/24/32/48/64/128/256/512/1024, `applymate.ico` (16–256), `applymate-favicon.ico` (16/32/48), favicon PNG, Apple touch icon, Android/PWA 192/512. Rendered with the bundled Chromium through Playwright and assembled by `branding/generate_exports.py`; ICO containers are built in pure Python.

Visual inspection: full logo and 48 px symbol confirmed correct and recognizable (gradient square, A, swoosh, briefcase, wordmark, gold underline).

## 3. Exact files changed

- `branding/` (source SVGs, `generate_exports.py`, `exports/`, `BRAND-GUIDELINES.md`) — new.
- `frontend/src/components/branding/ApplyMateIcon.vue`, `ApplyMateLogo.vue` — new reusable components.
- `frontend/src/assets/brand.css` (brand tokens), imported in `frontend/src/main.ts`.
- `frontend/src/pages/auth/Login.vue` (logo added), `frontend/src/components/navigation/SidebarNav.vue` (symbol replaces the "AM" placeholder).
- `src-tauri/tauri.conf.json`: `bundle.icon = ["icons/applymate.ico"]`.
- `src-tauri/icons/applymate.ico`, `installer/src/applymate.ico`.
- `installer/src/ApplyMate-Installer.nsi`: `Icon`, `UninstallIcon`, `MUI_ICON`, `MUI_UNICON`, welcome page, shortcuts with icon, desktop shortcut.
- `installer/src/packaging/build_payload.py` / `allowlist.py`: package `ApplyMate.ico` and `public/branding`.
- `backend/resources/views/app.blade.php`: favicon, apple touch, manifest, theme-color.
- `backend/public/branding/` (favicons, manifest, PWA icons).
- Rebuilt: `applymate-shell.exe` SHA-256 `8ae76e79dadfdb36550a1bbf1b0ae22467b7cfb9817ffe7c182d7dd674d1537e` (MSVC 14.52 + Windows SDK 10.0.26100).

## 4. Final installer

`project-management/builds/P8-2-Desktop-UI-0.1.0-p8-2-rc1/artifacts/ApplyMate-Setup-0.1.0-p8-5-rc1-unsigned.exe`
- 603,840,241 bytes
- SHA-256 `41a9fcab99d9fa5caaddec4e7f844d72968df34012e63220a9ad2fdb753b5862`
- Payload: 13,177 hashed files, aggregate `38f1254f8afdea59ede0bbdc9eca6aef5b5412d914a9057a04792d517b9c6d60`
- Explicit allowlist only; previous RC artifacts (RC2, p8-4) preserved unchanged.

## 5. Installed acceptance (`%LOCALAPPDATA%\ApplyMate-Acceptance\P8-5-Branded\ApplyMate App`)

| Check | Result |
|---|---|
| Silent install, no UAC | exit 0 |
| Installed version | `0.1.0-p8-5-rc1` |
| Installed `ApplyMate.exe` icon resource | present (extractable 32×32) |
| Start Menu shortcut target | `…\ApplyMate App\ApplyMate.cmd` |
| Start Menu shortcut icon | `…\ApplyMate App\ApplyMate.ico,0` |
| Shortcut working directory | install root |
| Favicon packaged | yes |
| Desktop shortcut icon | not created / not verified (`DESKTOP_ICON=,0`) |
| Vue logo inside installed bundle | **NO** — installed `public/build` predates the branded frontend build (`am-bg` absent) |

## 6. Why PARTIAL

The Windows executable icon, shortcut icon, installer branding and the Vue branding components are implemented and built, but the final installer payload contains a **pre-branding frontend bundle** because `backend/public/build` was not re-staged after the branded `npm run build`. The installed dashboard therefore does not yet display the new logo. Fix: re-stage `public/build` and recompile the installer, then repeat the installed acceptance.

## 7. Remaining owner actions

1. Approve the re-stage/rebuild to embed the branded Vue bundle.
2. Manually confirm the visible dashboard (WebView2 render cannot be screenshotted in this session).
3. The `applymate_p7_1` incident on port 3306 remains open and untouched. No 3306 access occurred in this task.

## 8. Safety

HEAD unchanged, 0 staged, no commit/push/clean/reset, XAMPP and ports 3306/8000 untouched, prior release artifacts preserved.
