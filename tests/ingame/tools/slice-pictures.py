"""Writes the pictures of `/stdtest engine slices` (src/slices.wowlua) to
media/slices/. Run from tests/ingame: python3 tools/slice-pictures.py

slice<n>.png: a quarter of the side is each band. Solid corners (red top
left, green top right, blue bottom left, yellow bottom right); edges that get
brighter along their length (top cyan and bottom magenta left to right, left
orange and right purple top to bottom), so a stretched edge shows one ramp and
a tiled one several; a checkered centre (cells of a sixteenth of the side).
slice512q.png: slice256 in the top left quarter, black elsewhere.
mask256.png: white, opaque inside a rounded square of corner radius 64.
zone256.png: a zone plate, which aliases into rings when drawn small unless
sampled from mipmaps.
"""

import math
import os

from PIL import Image, ImageDraw

OUT = os.path.join("media", "slices")


def ramp(base, t):
    return tuple(int(c * (0.25 + 0.75 * t)) for c in base)


def slice_picture(n):
    b = n // 4
    img = Image.new("RGBA", (n, n))
    px = img.load()
    corners = {(0, 0): (255, 0, 0), (1, 0): (0, 200, 0), (0, 1): (0, 0, 255), (1, 1): (255, 220, 0)}
    cell = n // 16
    for y in range(n):
        for x in range(n):
            cx = 0 if x < b else (2 if x >= n - b else 1)
            cy = 0 if y < b else (2 if y >= n - b else 1)
            along_x = (x - b) / (n - 2 * b - 1)
            along_y = (y - b) / (n - 2 * b - 1)
            if cx != 1 and cy != 1:
                c = corners[(cx // 2, cy // 2)]
            elif cy == 0:
                c = ramp((0, 255, 255), along_x)
            elif cy == 2:
                c = ramp((255, 0, 255), along_x)
            elif cx == 0:
                c = ramp((255, 128, 0), along_y)
            elif cx == 2:
                c = ramp((160, 64, 255), along_y)
            else:
                c = (230, 230, 230) if ((x // cell) + (y // cell)) % 2 == 0 else (90, 90, 90)
            px[x, y] = c + (255,)
    return img


def main():
    os.makedirs(OUT, exist_ok=True)
    s256 = slice_picture(256)
    s256.save(os.path.join(OUT, "slice256.png"))
    slice_picture(512).save(os.path.join(OUT, "slice512.png"))

    q = Image.new("RGBA", (512, 512), (0, 0, 0, 255))
    q.paste(s256, (0, 0))
    q.save(os.path.join(OUT, "slice512q.png"))

    m = Image.new("RGBA", (256, 256), (255, 255, 255, 0))
    ImageDraw.Draw(m).rounded_rectangle((0, 0, 255, 255), radius=64, fill=(255, 255, 255, 255))
    m.save(os.path.join(OUT, "mask256.png"))

    z = Image.new("RGBA", (256, 256))
    zp = z.load()
    for y in range(256):
        for x in range(256):
            r2 = (x - 128) ** 2 + (y - 128) ** 2
            v = int(127.5 + 127.5 * math.cos(math.pi * r2 / 256))
            zp[x, y] = (v, v, v, 255)
    z.save(os.path.join(OUT, "zone256.png"))


if __name__ == "__main__":
    main()
