#!/usr/bin/env python3
"""Draw docs/images/social-preview.png, the 1280x640 card shown when a link to the repository
or the website is shared.

    python3 scripts/make-social-preview.py        # needs Pillow (pip install pillow)

It is put together from files already in the repository: the app icon, the Inter fonts and the
dark History screenshot (docs/images/history-dark.png), so it follows the app's look. Run it
again after that screenshot changes, then `oxipng -o 4 --strip safe` the result.
"""

import pathlib

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = pathlib.Path(__file__).resolve().parent.parent
W, H = 1280, 640
BACKGROUND = (13, 14, 17)
TEXT = (236, 238, 242)
MUTED = (167, 173, 184)
CORAL = (240, 131, 113)
BORDER = (58, 62, 72)


def font(weight, size):
    return ImageFont.truetype(str(ROOT / "assets" / "fonts" / f"inter-{weight}.otf"), size)


def main():
    card = Image.new("RGB", (W, H), BACKGROUND)
    # A soft coral light behind the text, as on the website's first screen.
    ImageDraw.Draw(card).ellipse((-240, -300, 520, 340), fill=(46, 24, 23))
    card = card.filter(ImageFilter.GaussianBlur(110))
    draw = ImageDraw.Draw(card)

    icon = Image.open(ROOT / "assets" / "icons" / "png" / "256.png").convert("RGBA").resize((96, 96), Image.LANCZOS)
    card.paste(icon, (76, 144), icon)
    draw.text((72, 270), "ClipCraft", font=font("semibold", 84), fill=TEXT)
    for row, line in enumerate(("A private, keyboard-first", "clipboard manager for macOS,", "Windows and Linux.")):
        draw.text((74, 380 + row * 42), line, font=font("regular", 31), fill=MUTED)
    draw.text((74, 532), "Open source · Rust + egui · MIT OR Apache-2.0", font=font("medium", 21), fill=CORAL)

    # The History window, cut off by the right and bottom edges of the card.
    shot = Image.open(ROOT / "docs" / "images" / "history-dark.png").convert("RGB")
    scale = 0.6
    shot = shot.resize((round(shot.width * scale), round(shot.height * scale)), Image.LANCZOS)
    left, top, radius = 624, 94, 22
    mask = Image.new("L", shot.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, shot.width + radius, shot.height + radius), radius, fill=255)
    card.paste(shot, (left, top), mask)
    ImageDraw.Draw(card).rounded_rectangle(
        (left - 1, top - 1, left + shot.width + radius, top + shot.height + radius), radius, outline=BORDER, width=2
    )

    card.save(ROOT / "docs" / "images" / "social-preview.png")


if __name__ == "__main__":
    main()
