#!/usr/bin/env python3
"""Makes the chrome faceplate (Panasonic CQ-DF801U): the unlit face, its lights, its keys pressed, and the
pictures behind the text on its display. Units: a 1848x562 grid; the face is in chrome_face.py."""
from pathlib import Path
import numpy as np
from scipy.ndimage import gaussian_filter
from chrome_face import DEFS, GLASS, H, W, face, key_shapes, lights
from faceplate import Plate, mix, over, step

ROOT = Path(__file__).parent.parent
# How the outer frame shades from its outer edge to the inner one: at the top, the sides and the bottom.
SHADES = [165, 236, 250, 252, 250, 248, 241, 232, 196, 118], [120, 226, 176, 160, 160, 158, 157, 155, 148, 70], [70, 72, 98, 126, 146, 170, 163, 156, 146, 100]
COLUMNS, ROWS = 240, 64

def pictures():
    """Brightness of the dots, from 0 to 255, in few steps and dithered as on the real display."""
    yy, xx = np.mgrid[0:ROWS, 0:COLUMNS].astype(float)
    bayer = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) / 16 + 1 / 32
    grid = np.tile(bayer, (ROWS // 4, COLUMNS // 4))
    def finish(name, v, levels=9):
        v = np.floor(v.clip(0, .999) * (levels - 1) + grid) / (levels - 1)
        (ROOT / "assets" / "scenes" / f"{name}.gray").write_bytes((v * 255).round().astype("uint8").tobytes())
    rng = np.random.default_rng(12)

    # A street at dusk, as in Panasonic's own photograph.
    horizon = 37
    v = .02 + .2 * (yy / horizon).clip(0, 1) ** 2
    towers = [(0, 9, 34, .5), (9, 62, 2, .55), (62, 80, 4, .5), (80, 88, 15, .72), (88, 98, 7, .6), (98, 115, 2, .62), (115, 121, 20, .7), (121, 134, 22, .78), (134, 141, 29, .8), (141, 143, 18, .85), (143, 154, 30, .8),
              (154, 163, 9, .75), (163, 172, 14, .7), (172, 194, 22, .8), (194, 203, 23, .7), (203, 214, 7, .5), (214, 226, 12, .6), (226, 240, 5, .48)]
    for a, b, top, tone in towers:
        rows = slice(top, horizon)
        v[rows, a:b] = min(1.15 * tone, .9) * (.5 + .5 * ((yy[rows, a:b] - top) / (horizon - top)) ** .8)
        for y in range(top + 3, horizon - 3, 3):
            for x in range(a + 2, b - 2, 3):
                if rng.random() < .5: v[y, x:x + 2] *= .62 if rng.random() < .7 else 1.3
    road = yy >= horizon
    far = ((yy - horizon) / (ROWS - horizon)).clip(0, 1)
    v[road] = (.62 - .36 * far ** .6)[road]
    side = np.abs(xx - 128) > 26 + 150 * far
    v[road & side] *= .55
    finish("city", v)

    # The sea under a low moon.
    horizon = 30
    v = .03 + .3 * (yy / horizon).clip(0, 1) ** 2.2
    moon = np.hypot(xx - 128, (yy - 19) * 1.05)
    v = np.maximum(v, .95 * (moon < 10.5)) + .22 * np.exp(-((moon - 10.5).clip(0) / 9))
    for x0, w, h in ((20, 46, 9), (52, 30, 5), (205, 40, 11), (232, 26, 7)):
        hill = horizon - h * np.cos(((xx - x0) / w).clip(-1, 1) * np.pi / 2) ** .8
        v[(yy >= hill) & (np.abs(xx - x0) < w)] = .1
    sea = yy >= horizon
    far = ((yy - horizon) / (ROWS - horizon)).clip(0, 1)
    wave = np.sin(yy * (2.6 - 1.4 * far) + 2.2 * np.sin(xx * .045 + yy * .8) + xx * .03)
    glint = np.exp(-((xx - 128) / (9 + 46 * far)) ** 2)
    v[sea] = (.34 - .17 * far + .07 * wave + glint * (.34 + .3 * wave))[sea]
    finish("sea", v)

    # Mountains under the stars.
    v = .02 + .16 * (yy / 44) ** 2
    for _ in range(70):
        y, x = rng.integers(0, 30), rng.integers(0, COLUMNS); v[y, x] = rng.choice([.45, .7, 1])
    for base, tall, tone, seed in ((40, 26, .62, 3), (48, 18, .42, 5), (58, 14, .22, 8)):
        r = np.random.default_rng(seed); line = np.zeros(COLUMNS)
        for k in range(1, 7): line += np.abs(np.sin(np.arange(COLUMNS) * k * .011 * (1 + r.random()) + r.random() * 6)) / k ** 1.1
        top = base - tall * (line - line.min()) / np.ptp(line)
        inside = yy >= top
        lit = tone * (.55 + .45 * np.exp(-(yy - top) / 7)) * (1 + .3 * np.tanh(gaussian_filter(np.gradient(top), 5) * 6)[None])
        v[inside] = np.broadcast_to(lit, v.shape)[inside]
    finish("hills", v)

def main():
    (ROOT / "assets" / "scenes").mkdir(parents=True, exist_ok=True)
    pictures()
    plate = Plate(ROOT / "ui" / "chrome", H, DEFS)
    drawn, save = plate.drawn, plate.save
    frame, edge, solid = plate.trim((64, 37, 1784, 519), 36, SHADES, [.985, .995, 1], 2)
    unlit = over(np.zeros((H, W, 3)), drawn(face(), mode="RGBA"))
    # The painted metal has a fine grain; the glass, the prints and the dark ends do not.
    light, colour = unlit.max(2), unlit.max(2) - unlit.min(2)
    metal = step(gaussian_filter(light, 1), 70, 110) * (1 - step(gaussian_filter(colour, 1), 22, 40))
    unlit = mix(unlit + (plate.grain(3, .55, 1.8) * metal)[..., None], frame, solid)
    save("off", unlit, edge)
    glow = drawn(lights(), mode="RGBA")
    save("lit", glow[..., :3], glow[..., 3] / 255 * (1 - solid))

    whole = over(unlit, glow)
    # The halves of a key fade into each other, and each key lights up to its own edge.
    yy, xx = plate.grid()
    one, two, disc = map(drawn, key_shapes())
    one = one * np.where((xx < 280) | (xx > 1600) & (yy > 160), step(np.abs(yy - np.where(xx < 900, 278.0, 291.0)), 0, 30), 1)
    two = two * np.where((xx > 290) & (xx < 500), step(np.abs(xx - 397.0), 0, 24), 1)
    save("hot", whole * 1.12 + 34, one)
    save("hot-knob", whole * 1.12 + 34, two)
    save("hot-disc", whole * 1.12 + 34, disc)
    # In the list of radios its display shows the city, in the colours of src/ui/chrome.rs.
    city = np.frombuffer((ROOT / "assets" / "scenes" / "city.gray").read_bytes(), "u1").reshape(ROWS, COLUMNS)
    tones = np.stack([np.interp(city, [0, 80, 150, 215, 255], c) for c in ([3, 2, 0, 10, 120], [6, 44, 104, 172, 234], [24, 146, 206, 232, 255])], -1)
    y, x = (np.arange(248) * ROWS // 248)[:, None], np.arange(930) * COLUMNS // 930
    whole[158:406, 547:1477] = tones[y, x]
    plate.thumb(whole, edge)

if __name__ == "__main__":
    main()
