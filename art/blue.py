#!/usr/bin/env python3
"""Cuts the blue faceplate (DEH-P7600MP) out of its photograph: the unlit face, its lights, and its keys pressed.

Units: a 1848x594 grid whose origin is (28, 244) in the photograph scaled to 1900 pixels wide.
"""
import io, subprocess
from pathlib import Path
import numpy as np
from PIL import Image, ImageFilter

HERE = Path(__file__).parent
OUT = HERE.parent / "ui" / "blue"
X, Y, W, H = 28, 244, 1848, 594
PIXELS = (629, 448, 1298, 616)  # the lit part of the display
SHAPES = {  # keys, in the scaled photograph
    "clock": "M130 362H173Q179 362 182 367L226 440L160 543H127Q124 543 124 538V368Q124 362 130 362Z",
    "src": "M127 563H160L274 668L268 684L246 714Q242 722 230 721Q170 717 130 707Q124 705 124 698V566Z",
    "back": "M1739 358H1781Q1787 358 1787 364V538Q1787 543 1782 543H1750L1684 440L1729 364Q1732 358 1739 358Z",
    "enter": "M1750 563H1782Q1787 563 1787 567V694Q1787 701 1780 703Q1730 714 1672 716Q1660 717 1657 708L1640 672Z",
    "eq": "M296 706H386Q392 706 396 709L441 742Q444 746 438 746L414 745Q350 739 316 733Q306 731 302 724L292 710Q291 706 296 706Z",
    "eqex": "M1614 702L1536 704Q1530 704 1525 707L1468 740Q1463 745 1469 745L1497 744Q1560 738 1594 733Q1604 731 1607 725L1618 706Q1619 702 1614 702Z",
    "eject": "M1658 367a22 22 0 1 0 44 0a22 22 0 1 0 -44 0Z",
    "up": "M1614 453H1633L1630 473H1617Z", "down": "M1614 632H1633L1630 612H1617Z", "left": "M1536 533L1557 535V549L1536 551Z", "right": "M1711 533L1690 535V549L1711 551Z",
    **{n: f"M{x-10} {y-16}H{x+10}Q{x+22} {y-16} {x+22} {y-4}V{y+4}Q{x+22} {y+16} {x+10} {y+16}H{x-10}Q{x-22} {y+16} {x-22} {y+4}V{y-4}Q{x-22} {y-16} {x-10} {y-16}Z"
       for n, x, y in (("disp", 492.5, 493.5), ("clip", 492.5, 601), ("audio", 1416.5, 492), ("func", 1416.5, 599.5))},
    **{f"n{i+1}": f"M{a} 719H{b}V740H{a}Z" for i, (a, b) in enumerate(((575, 668), (719, 798), (850, 930), (981, 1061), (1112, 1193), (1243, 1338)))}}

def drawn(paths, blur):
    """The shapes as a soft mask; the corner keys stop at the knobs."""
    knobs = "".join(f'<circle cx="{x}" cy="{y}" r="135"/>' for x, y in ((285.5, 543), (1623.5, 542)))
    body = lambda names: "".join(f'<path d="{paths[n]}" fill="#fff"/>' for n in names)
    corners = ("clock", "src", "back", "enter")
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{X} {Y} {W} {H}" width="{W}" height="{H}">' + f'<rect x="{X}" y="{Y}" width="{W}" height="{H}"/>' + body(corners) + knobs + body(n for n in paths if n not in corners) + "</svg>"
    png = subprocess.run(["rsvg-convert"], input=svg.encode(), capture_output=True, check=True).stdout
    return np.asarray(Image.open(io.BytesIO(png)).convert("L").filter(ImageFilter.GaussianBlur(blur)), float) / 255

def photo(name, mode):
    im = Image.open(HERE / name).convert(mode)
    k = im.width / 1900
    return im.resize((W, H), Image.LANCZOS, box=(X * k, Y * k, (X + W) * k, (Y + H) * k))

def save(name, rgb, alpha):
    rgb = np.where(alpha[..., None] > 0, rgb, 0)
    im = Image.fromarray(np.dstack([rgb, alpha * 255]).round().clip(0, 255).astype("uint8"), "RGBA")
    # Shrinking a large picture a lot makes it shimmer, so there is a small one too.
    small = Image.fromarray(np.dstack([rgb * alpha[..., None], alpha * 255]).round().clip(0, 255).astype("uint8"), "RGBA").resize((W // 2, H // 2), Image.LANCZOS)
    a = np.asarray(small, float); a[..., :3] = a[..., :3] * 255 / np.maximum(a[..., 3:], 1)
    for n, picture in ((name, im), (f"{name}-small", Image.fromarray(a.clip(0, 255).astype("uint8"), "RGBA"))):
        picture.save(OUT / f"{n}.png", optimize=True)

def main():
    OUT.mkdir(exist_ok=True)
    whole = np.asarray(photo("blue-photo.jpeg", "RGB"), float)
    edge = np.asarray(photo("blue-mask.png", "L").filter(ImageFilter.MinFilter(3)).filter(ImageFilter.GaussianBlur(.8)), float) / 255
    face = whole.copy()
    l, t, r, b = PIXELS
    face[t - Y:b - Y, l - X:r - X] = (2, 3, 5)
    red, green, blue = (face[..., i] for i in range(3))
    coloured = np.maximum((blue - red - 24) / 40, (green - np.maximum(red, blue) - 8) / 26).clip(0, 1)
    coloured[:200, 560:1310] = 0; coloured[200:380, 580:1300] = 0
    glow = np.asarray(Image.fromarray((coloured * 255).astype("uint8")).filter(ImageFilter.MaxFilter(3)).filter(ImageFilter.GaussianBlur(1.2)), float) / 255
    grey = (face @ [.3, .5, .2])[..., None]
    dark = face * (1 - glow[..., None]) + (grey * .36 + np.array([4, 6, 12])) * glow[..., None]
    save("off", dark, edge)
    save("lit", face, np.clip(glow * 1.6, 0, 1) * edge)
    save("hot", face * 1.25 + 34, drawn(SHAPES, 1.4))
    Image.fromarray(np.dstack([whole, edge * 255]).round().clip(0, 255).astype("uint8"), "RGBA").resize((480, round(480 * H / W)), Image.LANCZOS).save(OUT / "thumb.png", optimize=True)

if __name__ == "__main__":
    main()
