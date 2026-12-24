"""What the drawn faceplates share: turning drawings into pictures, and the metal frame around them."""
import io, subprocess
import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

W = 1848

def step(v, lo, hi):
    t = ((v - lo) / (hi - lo)).clip(0, 1)
    return t * t * (3 - 2 * t)

def mix(a, b, t):
    return a + (b - a) * t[..., None]

def over(under, picture):
    return mix(under, picture[..., :3], picture[..., 3] / 255)

class Plate:
    def __init__(self, out, height, defs):
        self.out, self.h, self.defs = out, height, defs
        out.mkdir(exist_ok=True)

    def drawn(self, body, blur=0.0, mode="L"):
        """A drawing's opacity, or all of it; drawn twice as large and shrunk, for smooth edges."""
        svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {self.h}" width="{2 * W}" height="{2 * self.h}"><defs>{self.defs}</defs>{body}</svg>'
        png = subprocess.run(["rsvg-convert", "--unlimited"], input=svg.encode(), capture_output=True, check=True).stdout
        # Shrunk with the colours weighted by their opacity.
        a = np.asarray(Image.open(io.BytesIO(png)).convert("RGBa").resize((W, self.h), Image.BOX), float)
        if mode == "L":
            return gaussian_filter(a[..., 3], blur) / 255
        return np.dstack([a[..., :3] * 255 / np.maximum(a[..., 3:], 1), a[..., 3]])

    def part(self, name, body, box):
        """One part on its own, twice as large as on the grid."""
        x0, y0, x1, y1 = box; w, h = x1 - x0, y1 - y0
        svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x0} {y0} {w} {h}" width="{6 * w}" height="{6 * h}"><defs>{self.defs}</defs>{body}</svg>'
        png = subprocess.run(["rsvg-convert", "--unlimited"], input=svg.encode(), capture_output=True, check=True).stdout
        a = np.asarray(Image.open(io.BytesIO(png)).convert("RGBa").resize((2 * w, 2 * h), Image.BOX), float).copy()
        a[..., :3] = a[..., :3] * 255 / np.maximum(a[..., 3:], 1)
        Image.fromarray(a.round().clip(0, 255).astype("uint8"), "RGBA").save(self.out / f"{name}.png", optimize=True)

    def grid(self):
        return np.mgrid[0:self.h, 0:W]

    def rounded(self, x0, y0, x1, y1, r):
        """Distance to the edge of a rounded box, positive inside."""
        yy, xx = self.grid() + .5
        qx, qy = np.abs(xx - (x0 + x1) / 2) - (x1 - x0) / 2 + r, np.abs(yy - (y0 + y1) / 2) - (y1 - y0) / 2 + r
        return r - np.hypot(qx.clip(0), qy.clip(0)) - np.minimum(np.maximum(qx, qy), 0)

    def grain(self, seed, size, depth):
        noise = gaussian_filter(np.random.default_rng(seed).normal(size=(self.h, W)), size)
        return noise / noise.std() * depth

    def trim(self, hole, radius, shades, tint, depth=3.2):
        """The outer frame: its colour, its shape and the hole in it. `shades` go from the outer edge to the
        inner one, at the top, the sides and the bottom."""
        (left, top, _, bottom), (up, side, down) = hole, shades
        outer, inner = self.rounded(0, 0, W, self.h, 40), -self.rounded(*hole, radius)
        t = (outer / (outer + inner.clip(0)).clip(1e-6)).clip(0, 1)
        at = np.linspace(0, 1, len(up))
        yy, xx = self.grid() + .5
        upper = yy < self.h / 2
        dx, dy = np.minimum(xx, W - xx) / left, np.where(upper, yy / top, (self.h - yy) / (self.h - bottom))
        # Each side's shade turns into the next one's around the corner.
        w = step(dx - dy, -.9, .9)
        level = np.interp(t, at, side) * (1 - w) + np.where(upper, np.interp(t, at, up), np.interp(t, at, down)) * w
        level = gaussian_filter(level, 1.2) * (1.05 - .12 * yy / self.h) + self.grain(8, .6, depth)
        return level[..., None] * tint, (.5 + outer).clip(0, 1), (.5 + inner).clip(0, 1)

    def save(self, name, rgb, alpha):
        h = self.h
        rgb = np.where(alpha[..., None] > 0, rgb, 0)
        im = Image.fromarray(np.dstack([rgb, alpha * 255]).round().clip(0, 255).astype("uint8"), "RGBA")
        # Shrinking a large picture a lot makes it shimmer, so there is a small one too.
        small = Image.fromarray(np.dstack([rgb * alpha[..., None], alpha * 255]).round().clip(0, 255).astype("uint8"), "RGBA").resize((W // 2, h // 2), Image.LANCZOS)
        a = np.asarray(small, float).copy(); a[..., :3] = a[..., :3] * 255 / np.maximum(a[..., 3:], 1)
        for n, picture in ((name, im), (f"{name}-small", Image.fromarray(a.clip(0, 255).astype("uint8"), "RGBA"))):
            picture.save(self.out / f"{n}.png", optimize=True)

    def thumb(self, rgb, edge):
        """The small picture for the list of radios."""
        im = Image.fromarray(np.dstack([rgb, edge * 255]).round().clip(0, 255).astype("uint8"), "RGBA")
        im.resize((480, round(480 * self.h / W)), Image.LANCZOS).save(self.out / "thumb.png", optimize=True)
