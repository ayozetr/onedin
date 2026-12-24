#!/usr/bin/env python3
"""Makes the cassette radio (Philips DC480): its unlit face, its lights, its keys pressed, the parts that move,
and the tape. Units: a 1848x562 grid; the shapes are in philips_face.py."""
from pathlib import Path
from scipy.ndimage import gaussian_filter
import philips_face as f
from faceplate import Plate, over, step

OUT = Path(__file__).parent.parent / "ui" / "philips"

def main():
    plate = Plate(OUT, f.H, f.DEFS)
    drawn, save, part = plate.drawn, plate.save, plate.part
    edge = drawn(f.rect(0, 0, f.W, f.H, 13))
    unlit = drawn(f.face(), mode="RGBA")[..., :3]
    # The painted parts have a coarse grain; prints, glass and keys do not.
    light, colour = unlit.max(2), unlit.max(2) - unlit.min(2)
    paint = step(gaussian_filter(light, 1), 48, 62) * (1 - step(gaussian_filter(light, 1), 185, 215)) * (1 - step(gaussian_filter(colour, 1), 14, 30))
    yy, xx = plate.grid()
    paint *= (xx < 640) | (yy < 272) | (yy > 532)
    unlit = unlit + ((plate.grain(5, .8, 3.4) + plate.grain(9, 2.2, 1.6)) * paint)[..., None]
    save("off", unlit, edge)
    glow = drawn(f.lights(), mode="RGBA")
    save("lit", glow[..., :3], glow[..., 3] / 255)
    save("hot", unlit * 1.5 + 26, drawn(f.key_shapes()))

    part("ring", f.ring(100, 100), (0, 0, 200, 200))
    part("cap", f.cap(100, 100), (0, 0, 200, 200))
    part("slider", f.slider(40, 36), (0, 0, 80, 80))
    part("lines", f.lines(30), (0, 74, 60, 232))
    part("end", f.tape_end(), (0, 0, *f.TAPE))
    part("side", f.tape_side(), (0, 0, f.TAPE[0], 200))

    # In the hand and in the list of radios nothing moves, so there it is one picture.
    moving = "".join(f.lines(c) + f.slider(c, 154) for c in f.SLIDERS) + "".join(f.ring(*k) + f.cap(*k) for k in f.KNOBS)
    whole = over(unlit, drawn(moving, mode="RGBA"))
    save("whole", whole, edge)
    (OUT / "whole.png").unlink()
    plate.thumb(over(whole, glow), edge)

if __name__ == "__main__":
    main()
