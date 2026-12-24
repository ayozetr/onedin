#!/usr/bin/env python3
"""Makes the silver faceplate (Panasonic DFX888): the unlit face, its lights, and its keys pressed.

Units: a 1848x560 grid. The face is in silver_face.py and the display in silver_display.py.
"""
from pathlib import Path
import numpy as np
from scipy.ndimage import gaussian_filter
from faceplate import Plate, W, mix, over, step
from silver_display import dark_parts, steady_parts, write_shapes
from silver_face import DEFS, ROCKER, face, key_shapes, knob_shapes, lens, lights

H = 560
GLASS = (521, 157, 1537, 361)  # the display's window
# How the outer frame shades from its outer edge to the inner one: at the top, the sides and the bottom.
SHADES = [150, 214, 236, 226, 205, 188, 176, 168, 150, 96], [70, 118, 152, 160, 158, 152, 147, 142, 126, 78], [44, 84, 118, 132, 136, 140, 148, 162, 168, 120]

def main():
    plate = Plate(Path(__file__).parent.parent / "ui" / "silver", H, DEFS)
    drawn, save = plate.drawn, plate.save
    frame, edge, solid = plate.trim((53, 41, 1791, 525), 34, SHADES, [1, .993, .985])
    unlit = over(np.zeros((H, W, 3)), drawn(face(), mode="RGBA"))
    # The metal has a fine grain; the glass and the keys do not.
    light, colour = unlit.max(2), unlit.max(2) - unlit.min(2)
    metal = step(gaussian_filter(light, 1), 95, 130) * (1 - step(gaussian_filter(colour, 1), 14, 30))
    unlit = unlit + (plate.grain(3, .55, 2.6) * metal)[..., None]
    l, t, r, b = GLASS
    for x0, y0, x1, y1, tone, a in ((l - 2, t - 2, r + 2, b + 2, (30, 34, 52), .9), (l, t, r, b, (7, 8, 12), 1)):
        window = drawn(f'<rect x="{x0}" y="{y0}" width="{x1 - x0}" height="{y1 - y0}" rx="3"/>', .4)
        unlit = mix(unlit, np.array(tone, float), window * a)
    unlit = over(unlit, drawn(lens(), mode="RGBA"))
    unlit = mix(unlit, frame, solid)
    dark = drawn(dark_parts(), mode="RGBA"); dark[..., 3] *= .5
    off = over(unlit, dark)
    save("off", off, edge)

    glow, steady = drawn(lights(), mode="RGBA"), drawn(steady_parts(), mode="RGBA")
    glow[..., 3] *= 1 - solid
    a, g = steady[..., 3] / 255, glow[..., 3] / 255
    total = a + g * (1 - a)
    rgb = (steady[..., :3] * a[..., None] + glow[..., :3] * (g * (1 - a))[..., None]) / np.maximum(total, 1e-6)[..., None]
    save("lit", rgb, total)

    whole = mix(off, rgb, total)
    # Each key lights up to its own edge, and the two halves of one fade into each other. The knob and SEL
    # are apart, so that the box of a key next to them does not light a corner of theirs.
    yy, xx = plate.grid()
    volume = drawn(f'<path d="{ROCKER}"/>') * step(np.abs(yy - 294.0), 0, 40)
    halves = np.where(yy > 430, np.min([step(np.abs(xx - x), 0, 16) for x in (772.0, 1008.0, 1243.0)], 0), 1)
    save("hot", whole * 1.15 + 38, np.maximum(drawn(key_shapes()) * halves, volume))
    save("hot-knob", whole * 1.15 + 38, drawn(knob_shapes()) * step(np.abs(yy - 303.0), 0, 16))
    plate.thumb(whole, edge)
    write_shapes()

if __name__ == "__main__":
    main()
