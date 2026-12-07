#!/usr/bin/env python3
"""Draws the mod's original pixel art (needs Pillow):

icon.png                                       the launcher and Mods screen icon
assets/horizon_soundtrack/textures/gui/disc.png  8 frames of a spinning record
"""

import math
from pathlib import Path

from PIL import Image, ImageDraw

FRAMES, SIZE = 8, 32
ROOT = Path(__file__).resolve().parent.parent


def record(frame: int) -> Image.Image:
    img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    turn = frame * math.pi / FRAMES  # the two glints repeat every half turn
    for y in range(SIZE):
        for x in range(SIZE):
            dx, dy = x - 15.5, y - 15.5
            r = math.hypot(dx, dy)
            if r > 15.6:
                continue
            angle = (math.atan2(dy, dx) - turn) % math.pi
            glint = abs(angle - math.pi / 4) < 0.32
            if r > 14.4:
                colour = (8, 6, 14)
            elif r > 6.2:
                groove = int(r) % 3 == 0
                colour = (52, 44, 70) if groove else (30, 25, 44)
                if glint:
                    colour = (122, 108, 160) if groove else (84, 72, 118)
            elif r > 1.6:
                colour = (185, 156, 255) if angle < math.pi / 2 else (95, 215, 192)
            else:
                colour = (16, 12, 24)
            img.putpixel((x, y), colour + (255,))
    return img


def icon() -> Image.Image:
    img = Image.new("RGBA", (64, 64), (0, 0, 0, 255))
    draw = ImageDraw.Draw(img)
    for y in range(64):
        t = y / 63
        draw.line([(0, y), (63, y)], fill=(int(70 - 52 * t), int(40 - 28 * t), int(128 - 90 * t), 255))
    for x, y in [(6, 7), (14, 14), (55, 6), (47, 11), (60, 24), (4, 28), (33, 4)]:
        draw.point((x, y), fill=(230, 220, 255, 255))
    disc = record(0).resize((40, 40), Image.NEAREST)
    img.alpha_composite(disc, (6, 12))
    # A note leaning over the record's edge.
    white, shade = (255, 255, 255, 255), (185, 156, 255, 255)
    draw.rectangle([44, 14, 46, 36], fill=white)
    draw.rectangle([47, 14, 52, 17], fill=white)
    draw.rectangle([51, 18, 54, 22], fill=white)
    draw.rectangle([38, 34, 46, 40], fill=white)
    draw.rectangle([39, 41, 45, 41], fill=shade)
    # Equaliser along the bottom.
    for i, height in enumerate([4, 7, 10, 6, 9, 5, 8, 11, 6, 9, 4, 7]):
        x = 3 + i * 5
        draw.rectangle([x, 61 - height, x + 2, 60], fill=(95, 215, 192, 255))
        draw.rectangle([x, 61 - height, x + 2, 61 - height], fill=white)
    return img.resize((256, 256), Image.NEAREST)


sheet = Image.new("RGBA", (SIZE * FRAMES, SIZE), (0, 0, 0, 0))
for n in range(FRAMES):
    sheet.paste(record(n), (n * SIZE, 0))
sheet.save(ROOT / "assets/horizon_soundtrack/textures/gui/disc.png", optimize=True)
icon().save(ROOT / "icon.png", optimize=True)
