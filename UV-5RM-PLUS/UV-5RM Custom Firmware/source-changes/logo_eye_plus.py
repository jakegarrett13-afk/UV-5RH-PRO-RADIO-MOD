"""Draw a red + in each eye socket of the 160x128 RGB565 skull logo, in place, and rewrite its preview.

usage: py logo_eye_plus.py skull_logo.rgb565

The centres are the middle of each socket's dark pixels (the left eye is at x 66, the right at x 92,
mirrored about the skull's centre line). Every second row is a little dimmer, to match the logo's
scan lines. Running it again gives the same file.
"""
import os, struct, sys
from PIL import Image

W, H = 160, 128
EYES = [(66, 57), (92, 57)]
ARM, HALF_WIDTH = 4, 1  # 9 px across, 3 px thick
BRIGHT, DIM = (255, 24, 24), (208, 8, 8)


def rgb565(r, g, b):
    return struct.pack("<H", (r >> 3) << 11 | (g >> 2) << 5 | b >> 3)


path = sys.argv[1]
raw = bytearray(open(path, "rb").read())
assert len(raw) == W * H * 2, len(raw)

for cx, cy in EYES:
    for dy in range(-ARM, ARM + 1):
        for dx in range(-ARM, ARM + 1):
            if abs(dx) <= HALF_WIDTH or abs(dy) <= HALF_WIDTH:
                x, y = cx + dx, cy + dy
                raw[(y * W + x) * 2:(y * W + x) * 2 + 2] = rgb565(*(BRIGHT if y % 2 == 0 else DIM))
open(path, "wb").write(raw)

img = Image.new("RGB", (W, H))
for y in range(H):
    for x in range(W):
        v = struct.unpack_from("<H", raw, (y * W + x) * 2)[0]
        img.putpixel((x, y), ((v >> 11) << 3, ((v >> 5) & 63) << 2, (v & 31) << 3))
preview = os.path.splitext(path)[0] + "_preview.png"
img.resize((W * 4, H * 4), Image.NEAREST).save(preview)
print("wrote", path, "and", preview)
