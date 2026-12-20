"""Draws the icon: the spectrogram of a departure (dither haze, then a fan of
rising tones), in the waterfall colours, on a rounded tile. (Tile code from QSB.)

    python scripts/make-icon.py

Writes assets/icon_512.png, assets/icon.png (256) and assets/icon.ico.
"""
import numpy as np
from PIL import Image

N = 1024
STOPS = [(0.0, (0, 0, 4)), (0.2, (40, 11, 84)), (0.4, (101, 21, 110)),
         (0.6, (159, 42, 99)), (0.8, (237, 105, 37)), (1.0, (252, 255, 164))]

t = np.linspace(0.0, 1.0, N)[None, :]          # time, left to right
f = np.linspace(1.0, 0.0, N)[:, None]          # frequency, low at the bottom
rng = np.random.default_rng(7)
lock = 0.34
v = np.zeros((N, N))
# Dither haze before the lock.
haze = np.exp(-((f - 0.62) / 0.10) ** 2) * (0.45 + 0.55 * rng.random((N, N)))
v += haze * (t < lock) * np.clip(t / 0.08, 0, 1)
# A fan of tones after the lock: each is a multiple of the speed curve.
speed = 0.12 + 0.55 * np.clip((t - 0.02) / 0.98, 0, 1) ** 0.75
for order, gain in [(0.16, 1.0), (0.42, 0.75), (0.56, 0.95), (0.80, 0.6), (1.06, 1.0), (1.20, 0.8), (1.62, 0.5)]:
    line = np.exp(-((f - order * speed) / 0.011) ** 2)
    v += gain * line * ((t >= lock) | (order < 0.3))
v = np.clip(v, 0, 1) ** 0.8
v = 0.06 + 0.94 * v

xs = np.array([s[0] for s in STOPS])
rgb = np.stack([np.interp(v, xs, [s[1][c] for s in STOPS]) for c in range(3)], -1)

r = 0.22 * N
y, x = np.mgrid[0:N, 0:N] + 0.5
dx = np.maximum(np.maximum(r - x, x - (N - r)), 0)
dy = np.maximum(np.maximum(r - y, y - (N - r)), 0)
alpha = np.clip(r - np.hypot(dx, dy) + 0.5, 0, 1)
img = Image.fromarray(np.dstack([rgb, alpha * 255]).astype(np.uint8), "RGBA")

big = img.resize((512, 512), Image.LANCZOS)
big.save("assets/icon_512.png")
big.resize((256, 256), Image.LANCZOS).save("assets/icon.png")
big.save("assets/icon.ico", sizes=[(s, s) for s in (16, 24, 32, 48, 64, 128, 256)])
