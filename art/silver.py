#!/usr/bin/env python3
"""Makes the silver faceplate (Panasonic DFX888): the unlit face, its lights, and its keys pressed.

Units: a 1848x560 grid. The face is in silver_face.py and the display in silver_display.py.
"""
import io, subprocess
from pathlib import Path
import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter
from silver_display import dark_parts, steady_parts, write_shapes
from silver_face import DEFS, face, lens, lights

HERE = Path(__file__).parent
OUT = HERE.parent / "ui" / "silver"
W, H = 1848, 560
GLASS = (521, 157, 1537, 361)  # the display's window
# How the outer frame shades from its outer edge to the inner one: at the top, the sides and the bottom.
TOP = [150, 214, 236, 226, 205, 188, 176, 168, 150, 96]
SIDE = [70, 118, 152, 160, 158, 152, 147, 142, 126, 78]
BOTTOM = [44, 84, 118, 132, 136, 140, 148, 162, 168, 120]
KEYS = {
    "band": "M316 131Q318 124 326 121Q370 99 424 95Q433 95 437 102L455 135Q440 143 410 147L343 165Q336 166 331 161Z",
    "src": "M377 452Q381 446 389 446L490 455L481 499Q478 507 468 507Q410 505 365 484Q358 480 361 474Z",
    "sel": "M298 415L353 431L305 482L254 466Q252 463 256 460Z",
    "prev": "M262 344A97 97 0 0 0 438 344Q350 374 262 344Z",
    "next": "M262 262A97 97 0 0 1 438 262Q350 232 262 262Z",
    "louder": "M228 160L270 205Q246 232 240 281L142 281Q160 205 228 160Z",
    "quieter": "M142 281L240 281Q246 370 300 405L243 435L212 444Q150 390 142 290Z",
    "ta": "M1757 200L1754 251Q1700 253 1656 228Q1652 224 1656 220Q1690 198 1757 200Z",
    "af": "M1756 326L1753 377Q1700 379 1652 354Q1648 350 1652 346Q1690 322 1756 326Z",
    "eject": "M1645 120H1752Q1758 121 1758 128V158Q1757 162 1750 162H1660Q1655 162 1653 156Z",
    "disp": "M588 440H628L622 472Q621 476 615 476H582Q577 475 579 469Z",
    "n1": "M676 441H772V487L666 482Q660 481 662 474Z", "n2": "M772 441H878L866 484Q864 490 857 490L772 487Z",
    "n3": "M912 440H1008V492H900Q894 491 896 484Z", "n4": "M1008 440H1117L1104 488Q1102 493 1096 493L1008 492Z",
    "n5": "M1147 439H1243V495H1134Q1129 494 1131 487Z", "n6": "M1243 439H1352L1339 490Q1337 496 1330 496L1243 495Z",
    "eq": "M1383 440H1482L1468 490Q1466 495 1460 495H1373Q1367 494 1369 487Z",
    "pty": "M1512 440H1610L1596 486Q1594 491 1588 491H1501Q1496 490 1498 483Z",
}

def drawn(body, blur=0.0, mode="L"):
    """A drawing's opacity, or all of it; drawn twice as large and shrunk, for smooth edges."""
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{2 * W}" height="{2 * H}"><defs>{DEFS}</defs>{body}</svg>'
    png = subprocess.run(["rsvg-convert", "--unlimited"], input=svg.encode(), capture_output=True, check=True).stdout
    # Shrunk with the colours weighted by their opacity.
    a = np.asarray(Image.open(io.BytesIO(png)).convert("RGBa").resize((W, H), Image.BOX), float)
    if mode == "L":
        return gaussian_filter(a[..., 3], blur) / 255
    return np.dstack([a[..., :3] * 255 / np.maximum(a[..., 3:], 1), a[..., 3]])

def step(v, lo, hi):
    t = ((v - lo) / (hi - lo)).clip(0, 1)
    return t * t * (3 - 2 * t)

def mix(a, b, t):
    return a + (b - a) * t[..., None]

def over(under, picture):
    return mix(under, picture[..., :3], picture[..., 3] / 255)

def rounded(x0, y0, x1, y1, r):
    """Distance to the edge of a rounded box, positive inside."""
    yy, xx = np.mgrid[0:H, 0:W] + .5
    qx, qy = np.abs(xx - (x0 + x1) / 2) - (x1 - x0) / 2 + r, np.abs(yy - (y0 + y1) / 2) - (y1 - y0) / 2 + r
    return r - np.hypot(qx.clip(0), qy.clip(0)) - np.minimum(np.maximum(qx, qy), 0)

def grain(seed, size, depth):
    noise = gaussian_filter(np.random.default_rng(seed).normal(size=(H, W)), size)
    return noise / noise.std() * depth

def trim():
    """The outer frame: its colour, its shape and the hole in it."""
    outer, inner = rounded(0, 0, W, H, 40), -rounded(53, 41, 1791, 525, 34)
    t = (outer / (outer + inner.clip(0)).clip(1e-6)).clip(0, 1)
    at = np.linspace(0, 1, len(TOP))
    yy, xx = np.mgrid[0:H, 0:W] + .5
    upper = yy < H / 2
    dx, dy = np.minimum(xx, W - xx) / 53, np.where(upper, yy / 41, (H - yy) / 35)
    # Each side's shade turns into the next one's around the corner.
    w = step(dx - dy, -.9, .9)
    level = np.interp(t, at, SIDE) * (1 - w) + np.where(upper, np.interp(t, at, TOP), np.interp(t, at, BOTTOM)) * w
    level = gaussian_filter(level, 1.2) * (1.05 - .12 * yy / H) + grain(8, .6, 3.2)
    return level[..., None] * [1, .993, .985], (.5 + outer).clip(0, 1), (.5 + inner).clip(0, 1)

def save(name, rgb, alpha):
    rgb = np.where(alpha[..., None] > 0, rgb, 0)
    im = Image.fromarray(np.dstack([rgb, alpha * 255]).round().clip(0, 255).astype("uint8"), "RGBA")
    # Shrinking a large picture a lot makes it shimmer, so there is a small one too.
    small = Image.fromarray(np.dstack([rgb * alpha[..., None], alpha * 255]).round().clip(0, 255).astype("uint8"), "RGBA").resize((W // 2, H // 2), Image.LANCZOS)
    a = np.asarray(small, float).copy(); a[..., :3] = a[..., :3] * 255 / np.maximum(a[..., 3:], 1)
    for n, picture in ((name, im), (f"{name}-small", Image.fromarray(a.clip(0, 255).astype("uint8"), "RGBA"))):
        picture.save(OUT / f"{n}.png", optimize=True)

def main():
    OUT.mkdir(exist_ok=True)
    frame, edge, solid = trim()
    unlit = over(np.zeros((H, W, 3)), drawn(face(), mode="RGBA"))
    # The metal has a fine grain; the glass and the keys do not.
    light, colour = unlit.max(2), unlit.max(2) - unlit.min(2)
    metal = step(gaussian_filter(light, 1), 95, 130) * (1 - step(gaussian_filter(colour, 1), 14, 30))
    unlit = unlit + (grain(3, .55, 2.6) * metal)[..., None]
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
    hot = drawn("".join(f'<path d="{p}"/>' for p in KEYS.values()), 1.4)
    # The two halves of the volume key fade into each other.
    yy, xx = np.mgrid[0:H, 0:W]
    rocker = (xx < 262) & (yy < 440)
    hot = np.where(rocker, hot * np.where(yy < 281, step(281.0 - yy, 0, 45), step(yy - 281.0, 0, 45)), hot)
    save("hot", whole * 1.15 + 38, hot)
    Image.fromarray(np.dstack([whole, edge * 255]).round().clip(0, 255).astype("uint8"), "RGBA").resize((480, round(480 * H / W)), Image.LANCZOS).save(OUT / "thumb.png", optimize=True)
    write_shapes()

if __name__ == "__main__":
    main()
