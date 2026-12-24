#!/usr/bin/env python3
"""Makes the silver faceplate (Panasonic DFX888) out of two photographs of it, one with its lights bright.

Units: the 1848x560 grid of both photographs, which are already straightened to match each other.
"""
import io, subprocess
from pathlib import Path
import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, median_filter
from silver_display import dark_parts, steady_parts, write_shapes

HERE = Path(__file__).parent
OUT = HERE.parent / "ui" / "silver"
W, H = 1848, 560
FACE = "M57 80Q57 45 92 45H1750Q1784 45 1784 80L1771 519H72Q60 519 60 508Z"  # what is seen inside the trim
GLASS = (521, 157, 1537, 361)  # the display's window
RIM = "M430 172Q560 172 648 226Q716 268 706 312Q694 352 640 380"  # edge of the lens over its left end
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
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}">{body}</svg>'
    png = subprocess.run(["rsvg-convert"], input=svg.encode(), capture_output=True, check=True).stdout
    im = Image.open(io.BytesIO(png))
    a = np.asarray(im.convert("RGBA"), float)
    return gaussian_filter(a[..., 3], blur) / 255 if mode == "L" else a

def shape(path, blur=.6):
    return drawn(f'<path d="{path}"/>', blur)

def step(v, lo, hi):
    t = ((v - lo) / (hi - lo)).clip(0, 1)
    return t * t * (3 - 2 * t)

def mix(a, b, t):
    return a + (b - a) * t[..., None]

def trim(photo):
    """The outer frame, without the scratches: its shading comes from the photograph, along each side."""
    def rounded(x0, y0, x1, y1, r):
        yy, xx = np.mgrid[0:H, 0:W] + .5
        qx, qy = np.abs(xx - (x0 + x1) / 2) - (x1 - x0) / 2 + r, np.abs(yy - (y0 + y1) / 2) - (y1 - y0) / 2 + r
        return np.hypot(qx.clip(0), qy.clip(0)) + np.minimum(np.maximum(qx, qy), 0) - r
    outer, inner = -rounded(0, 0, W, H, 40), rounded(55, 42, 1787, 524, 32)
    t = (outer / (outer + inner.clip(0)).clip(1e-6)).clip(0, 1)
    grey = photo.mean(2)
    at = np.linspace(0, 1, 40)
    top = np.interp(at, np.linspace(0, 1, 38), np.median(grey[5:43, 350:1450], 1))
    side = np.interp(at, np.linspace(0, 1, 48), np.median(grey[170:420, 6:54], 0))
    top, side = (gaussian_filter(v, 2) for v in (top, side))
    bottom = np.interp(at, [0, .12, .4, .8, 1], [58, 96, 150, 128, 92])
    yy, xx = np.mgrid[0:H, 0:W] + .5
    dx, dy = np.minimum(xx, W - xx) / 55, np.where(yy < H / 2, yy / 42, (H - yy) / 36)
    w = step(dx - dy, -.45, .45)
    level = np.interp(t, at, side) * (1 - w) + np.where(yy < H / 2, np.interp(t, at, top) * .93, np.interp(t, at, bottom)) * w
    level *= 1.06 - .16 * yy / H
    grain = gaussian_filter(np.random.default_rng(8).normal(size=(H, W)), .7) * 7
    rgb = (level + grain)[..., None] * [1, .99, .985]
    return rgb, (.5 + outer).clip(0, 1), (.5 + inner).clip(0, 1)

def clean(photo, lit):
    """The face in neutral light: no green table in the metal, no scratches in the glass."""
    r, g, b = (photo[..., i] for i in range(3))
    grey = photo @ [.32, .5, .18]
    blue = step(gaussian_filter(b - np.maximum(g, r) * 1.0, .8), 6, 30)
    # The glass is a dark navy throughout.
    dark = 1 - step(gaussian_filter(grey, 6), 45, 75)
    blue = np.maximum(blue, dark * step(gaussian_filter(b - g, 4), -2, 8))
    metal = grey[..., None] * [1.0, .99, .985]
    face = mix(metal, photo, blue)
    # The flash burnt the brightest metal; the other photograph did not.
    burnt = step(gaussian_filter(grey, 3), 205, 250) * (1 - blue)
    other = gaussian_filter((lit @ [.32, .5, .18]), 1.2)
    return mix(face, (np.minimum(grey, 252) * .45 + np.minimum(other, 225) * .5)[..., None] * [1, .99, .985], burnt)

def glass(face):
    """An empty window: its tone, and the edge of the lens."""
    l, t, r, b = GLASS
    out = face.copy()
    for x0, y0, x1, y1 in ((1545, 170, 1640, 385), (1640, 262, 1700, 318), (1625, 390, 1755, 470), (1600, 170, 1650, 340), (1585, 66, 1618, 100)):
        part = out[y0:y1, x0:x1]
        smooth = median_filter(part, (15, 15, 1)) if y0 > 100 else np.median(part, 1, keepdims=True).repeat(x1 - x0, 1)
        smooth = gaussian_filter(smooth, (3 if y0 > 100 else 0, 3, 0))
        yy, xx = np.mgrid[0:y1 - y0, 0:x1 - x0]
        e = step(np.minimum.reduce([yy, xx, y1 - y0 - 1 - yy, x1 - x0 - 1 - xx]).astype(float), 0, 9)
        out[y0:y1, x0:x1] = mix(part, smooth, e)
    window = drawn(f'<rect x="{l}" y="{t}" width="{r - l}" height="{b - t}" rx="3"/>', .8)
    yy = np.mgrid[0:H, 0:W][0]
    tone = np.array([11, 12, 16.]) + (yy[..., None] - t) / (b - t) * [-3, -3, -3]
    out = mix(out, tone, window)
    rim = drawn(f'<defs><linearGradient id="g" gradientUnits="userSpaceOnUse" x1="430" y1="170" x2="712" y2="330"><stop offset="0" stop-color="#fff" stop-opacity=".75"/><stop offset=".6" stop-color="#fff" stop-opacity=".3"/><stop offset="1" stop-color="#fff" stop-opacity=".14"/></linearGradient></defs><path d="{RIM}" fill="none" stroke="url(#g)" stroke-width="2"/>', .5)
    return mix(out, np.array([225, 225, 235.]), rim * window)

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
    photo, lit = (np.asarray(Image.open(HERE / f).convert("RGB"), float) for f in ("silver-photo.jpeg", "silver-lit.jpeg"))
    frame, edge, hole = trim(photo)
    face = glass(clean(photo, lit))
    keys = [shape(KEYS[k], 1) for k in ("band", "src", "ta", "af")]
    # Unlit, the blue keys are only blue plastic.
    unlit = face.copy()
    b = step(face[..., 2] - np.maximum(face[..., 0], face[..., 1]), 4, 26)
    grey = (face @ [.3, .5, .2])[..., None]
    unlit = mix(unlit, grey * [.50, .60, .86], b * .8)
    inside = shape(FACE, .9)
    ground = np.full((H, W, 3), 7.)
    off = mix(mix(ground, unlit, inside), frame, hole)
    dark = drawn(dark_parts(), 0, "RGBA")
    off = mix(off, dark[..., :3], dark[..., 3] / 255 * .5)
    save("off", off, edge)

    # The light: where the bright photograph is bluer than the other one, plus its lit legends.
    sat = lit[..., 2] - np.minimum(lit[..., 0], lit[..., 1])
    glow = step(gaussian_filter(sat, 1.2), 26, 95)
    glow[:, 1800:] = 0; glow[522:] = 0; glow[:47] = 0
    glow = np.maximum.reduce([glow] + [k for k in keys])
    legends = np.zeros((H, W))
    for x0, y0, x1, y1 in ((290, 250, 412, 340), (155, 212, 222, 415), (275, 440, 325, 475)):
        part = lit[y0:y1, x0:x1].min(2)
        legends[y0:y1, x0:x1] = step(part, 120, 190)
    glow = np.maximum(glow, legends * .9)
    window = drawn(f'<rect x="{GLASS[0]}" y="{GLASS[1]}" width="{GLASS[2] - GLASS[0]}" height="{GLASS[3] - GLASS[1]}"/>', 1)
    glow *= 1 - window
    light = lit * 1.08
    # The keys' names are sharper in the large photograph.
    fine = grey[..., 0] - gaussian_filter(grey[..., 0], 5)
    names = np.maximum.reduce(keys)
    light = light + (-np.abs(fine) * 1.3 * names)[..., None]
    alpha = glow * inside
    steady = drawn(steady_parts(), 0, "RGBA")
    a = steady[..., 3] / 255
    total = a + alpha * (1 - a)
    rgb = (steady[..., :3] * a[..., None] + light * (alpha * (1 - a))[..., None]) / np.maximum(total, 1e-6)[..., None]
    save("lit", rgb, total)

    hot = drawn("".join(f'<path d="{p}"/>' for p in KEYS.values()), 1.4)
    # The two halves of the volume key fade into each other.
    yy, xx = np.mgrid[0:H, 0:W]
    rocker = (xx < 262) & (yy < 440)
    hot = np.where(rocker, hot * np.where(yy < 281, step(281.0 - yy, 0, 45), step(yy - 281.0, 0, 45)), hot)
    save("hot", face * 1.25 + 40, hot)
    whole = mix(off, rgb, total)
    Image.fromarray(np.dstack([whole, edge * 255]).round().clip(0, 255).astype("uint8"), "RGBA").resize((480, round(480 * H / W)), Image.LANCZOS).save(OUT / "thumb.png", optimize=True)
    write_shapes()

if __name__ == "__main__":
    main()
