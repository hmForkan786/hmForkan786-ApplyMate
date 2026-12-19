"""Generate the complete ApplyMate branding asset package.

Sources are the official SVG masters in branding/source (derived from the
owner-supplied artwork). Rendering uses the locally bundled Chromium through
Playwright (high-quality antialiasing, transparent backgrounds). The ICO
containers are assembled here because Windows multi-resolution ICO files are
just a directory plus PNG-compressed entries.

Usage:
    python branding/generate_exports.py
"""

from __future__ import annotations

import re
import struct
import sys
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parent
SOURCE = ROOT / "source"
EXPORTS = ROOT / "exports"

ICON_SIZES = (16, 24, 32, 48, 64, 128, 256, 512, 1024)
NAVY = "#07164F"
WHITE = "#FFFFFF"


def read(name: str) -> str:
    return (SOURCE / name).read_text(encoding="utf-8")


def strip_background(svg: str) -> str:
    return re.sub(r'<rect[^>]*fill="url\(#(?:bg|glow)\)"[^>]*/>', "", svg)


def monochrome(svg: str, color: str) -> str:
    svg = strip_background(svg)
    svg = re.sub(r'fill="url\(#[^)]+\)"', f'fill="{color}"', svg)
    svg = re.sub(r'stroke="url\(#[^)]+\)"', f'stroke="{color}"', svg)
    svg = re.sub(r'fill="#[0-9A-Fa-f]{6}"', f'fill="{color}"', svg)
    svg = re.sub(r'stroke="#[0-9A-Fa-f]{6}"', f'stroke="{color}"', svg)
    return svg


def horizontal_logo() -> str:
    icon = read("applymate-icon.svg")
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1600 400" width="100%" height="100%">
  <g transform="translate(28,28) scale(0.34)">{icon.split(">", 1)[1].rsplit("</svg>", 1)[0]}</g>
  <text x="430" y="252" font-family="Segoe UI, Arial, sans-serif" font-weight="700" font-size="150">
    <tspan fill="#FFFFFF">Apply</tspan><tspan fill="#12D9F4">Mate</tspan>
  </text>
  <path d="M436 300 Q700 330 964 288" fill="none" stroke="#FFB21A" stroke-width="8" stroke-linecap="round" opacity="0.9"/>
</svg>'''


def render(page, svg: str, size: int, out: Path, background: str | None = None) -> None:
    page.set_viewport_size({"width": size, "height": size})
    page.set_content(
        f'<html><body style="margin:0;overflow:hidden;background:{background or "transparent"}">'
        f'<div style="width:{size}px;height:{size}px">{svg}</div></body></html>'
    )
    page.screenshot(path=str(out), omit_background=background is None)


def write_ico(pngs: list[tuple[int, bytes]], out: Path) -> None:
    header = struct.pack("<HHH", 0, 1, len(pngs))
    offset = 6 + 16 * len(pngs)
    directory = b""
    data = b""
    for size, png in pngs:
        dimension = 0 if size >= 256 else size
        directory += struct.pack("<BBBBHHII", dimension, dimension, 0, 0, 1, 32, len(png), offset + len(data))
        data += png
    out.write_bytes(header + directory + data)


def main() -> int:
    EXPORTS.mkdir(parents=True, exist_ok=True)
    icon_svg = read("applymate-icon.svg")
    logo_svg = read("applymate-logo.svg")
    rendered: dict[str, Path] = {}

    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(headless=True)
        page = browser.new_page(device_scale_factor=1)

        for size in ICON_SIZES:
            out = EXPORTS / f"applymate-icon-{size}.png"
            render(page, icon_svg, size, out)
            rendered[size] = out
        # Browser/PWA sizes not in the master ladder.
        for size, name in ((180, "applymate-apple-touch-icon.png"),
                           (192, "applymate-android-icon-192.png"),
                           (32, "applymate-favicon-32.png"),
                           (512, "applymate-android-icon-512.png")):
            render(page, icon_svg, size, EXPORTS / name)

        render(page, logo_svg, 1024, EXPORTS / "applymate-logo-full.png")
        render(page, logo_svg, 1024, EXPORTS / "applymate-logo-full-transparent.png")
        render(page, logo_svg, 1024, EXPORTS / "applymate-logo-light-background.png", WHITE)
        render(page, logo_svg, 1024, EXPORTS / "applymate-logo-dark-background.png", NAVY)
        render(page, monochrome(logo_svg, WHITE), 1024,
               EXPORTS / "applymate-logo-monochrome-white.png")
        render(page, monochrome(logo_svg, NAVY), 1024,
               EXPORTS / "applymate-logo-monochrome-dark.png")
        render(page, icon_svg, 1024, EXPORTS / "applymate-icon-master.png")
        render(page, icon_svg, 1024, EXPORTS / "applymate-icon-transparent.png")
        # Horizontal lockup rendered at 1600x400.
        page.set_viewport_size({"width": 1600, "height": 400})
        page.set_content(
            '<html><body style="margin:0;background:transparent">'
            + horizontal_logo() + "</body></html>"
        )
        page.screenshot(path=str(EXPORTS / "applymate-logo-horizontal.png"), omit_background=True)
        browser.close()

    write_ico([(s, rendered[s].read_bytes()) for s in (16, 24, 32, 48, 64, 128, 256)],
              EXPORTS / "applymate.ico")
    write_ico([(s, rendered[s].read_bytes()) for s in (16, 32, 48)],
              EXPORTS / "applymate-favicon.ico")

    expected = [
        "applymate-logo-full.png", "applymate-logo-full-transparent.png",
        "applymate-icon-master.png", "applymate-icon-transparent.png",
        "applymate-logo-horizontal.png", "applymate-logo-light-background.png",
        "applymate-logo-dark-background.png", "applymate-logo-monochrome-white.png",
        "applymate-logo-monochrome-dark.png", "applymate-favicon.ico", "applymate.ico",
        "applymate-apple-touch-icon.png", "applymate-android-icon-192.png",
        "applymate-android-icon-512.png", "applymate-favicon-32.png",
    ] + [f"applymate-icon-{s}.png" for s in ICON_SIZES]
    missing = [name for name in expected if not (EXPORTS / name).is_file()]
    print({"exported": len(expected) - len(missing), "missing": missing})
    return 0 if not missing else 1


if __name__ == "__main__":
    sys.exit(main())
