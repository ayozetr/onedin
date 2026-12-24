#!/usr/bin/env python3
"""Makes the Sony CDX-G1200U: its unlit face, its lights, its keys pressed, its knob and the marks of its display.
Units: a 1848x570 grid; the shapes are in sony_face.py."""
from pathlib import Path
import numpy as np
from PIL import Image
import sony_face as f
from faceplate import Plate, over, step

OUT = Path(__file__).parent.parent / "ui" / "sony"

def knob():
    """Spun metal: it gleams in rays, and has a bright bevel."""
    n = 960
    y, x = (np.mgrid[0:n, 0:n] + .5 - n / 2) / (n / 2) * 120
    r, a = np.hypot(x, y), np.degrees(np.arctan2(y, x)) % 360
    ray = lambda at, wide: np.exp(-((a - at + 180) % 360 - 180) ** 2 / (2 * wide ** 2))
    light = 27 + 30 * (ray(0, 11) + ray(180, 11)) + 74 * (ray(52, 13) + ray(133, 15)) + 88 * (ray(232, 14) + ray(309, 14))
    light *= 1 + .16 * np.sin(r / 98.5 * np.pi * 88) * step(r, 4, 16)
    bevel = step(r, 97.5, 98.8)
    edge = 92 + 125 * ray(232, 34) + 70 * ray(310, 32) - 50 * ray(90, 60)
    light = light * (1 - bevel) + edge * bevel
    light *= 1 - .85 * step(r, 97, 97.8) * (1 - step(r, 98.6, 99.4))
    alpha = 1 - step(r, 100.3, 101.1)
    rgb = light[..., None] * [1, 1, 1.02]
    im = Image.fromarray(np.dstack([rgb * alpha[..., None], alpha * 255]).clip(0, 255).astype("uint8"), "RGBa")
    im.resize((480, 480), Image.BOX).convert("RGBA").save(OUT / "knob.png", optimize=True)
    return np.asarray(im.resize((240, 240), Image.BOX).convert("RGBA"), float)

def main():
    plate = Plate(OUT, f.H, f.DEFS)
    drawn, save = plate.drawn, plate.save
    edge = drawn(f.placed(f.FRAME))
    unlit = drawn(f.face(), mode="RGBA")[..., :3]
    # The frame has a fine grain.
    x0, y0, x1, y1 = f.HOLE
    frame = edge * (1 - drawn(f.placed(f.rect(x0, y0, x1, y1, 50))))
    unlit = unlit + (plate.grain(5, .6, 2.6) * frame)[..., None]
    save("off", unlit, edge)
    free = 1 - drawn(f.knob_shape())
    glow = drawn(f.lights(), mode="RGBA")
    glow[..., 3] *= free
    save("lit", glow[..., :3], glow[..., 3] / 255)
    save("hot", over(unlit, glow) * 1.35 + 24, drawn(f.key_shapes()) * free)
    for name, body in f.LCD.items():
        plate.part(name, f.ink("#f7f4fb", body), (-25, -16, 25, 18))

    # In the hand and in the list of radios nothing moves, so there it is one picture.
    cx, cy = round(f.KNOB[0] * f.K - f.DX), round(f.KNOB[1] * f.K - f.DY)
    whole = unlit.copy()
    whole[cy - 120:cy + 120, cx - 120:cx + 120] = over(whole[cy - 120:cy + 120, cx - 120:cx + 120], knob())
    save("whole", whole, edge)
    (OUT / "whole.png").unlink()
    plate.thumb(over(whole, glow), edge)

if __name__ == "__main__":
    main()
