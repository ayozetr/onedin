#!/usr/bin/env python3
"""Makes what shows when a disc goes in or out: the disc, lying flat before the driver, and the slot behind
the faceplates that fold down."""
from pathlib import Path
import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter
from faceplate import Plate, step
from silver_face import blur, grad, text, path

OUT = Path(__file__).parent.parent / "ui" / "disc"
W, H = 1720, 482
SLOT = 113

def save(name, rgb, alpha):
    a = np.dstack([rgb.clip(0, 255) * alpha[..., None], alpha * 255])
    small = a.reshape(a.shape[0] // 2, 2, a.shape[1] // 2, 2, 4).mean((1, 3))
    small[..., :3] *= 255 / np.maximum(small[..., 3:], 1)
    Image.fromarray(small.round().clip(0, 255).astype("uint8"), "RGBA").save(OUT / f"{name}.png", optimize=True)

def disc():
    """1218x376, of which the last 10 rows are its edge; drawn twice as large."""
    w, h, thick = 2436, 732, 20
    yy, xx = np.mgrid[0:h + thick, 0:w] + .5
    def flat(shift):
        x, y = (xx - w / 2) / (w / 2), (yy - shift - h / 2) / (h / 2)
        return np.hypot(x, y), np.arctan2(y, x)
    r, a = flat(0)
    soft = lambda edge, width=.004: step(edge - r, -width, width)
    # Two pairs of gleams, whose colours fan out across them.
    tone = 150 + 26 * np.cos(2 * a + .5) + 10 * np.cos(5 * a)
    rgb = np.repeat(tone[..., None], 3, 2)
    for angle, width, force in ((-2.35, .34, 1.0), (.80, .34, 1.0), (-.72, .17, .55), (2.42, .17, .55)):
        off = np.angle(np.exp(1j * (a - angle)))
        gleam = np.exp(-(off / width) ** 2) * force
        hue = off / width * 2.1 + r * 5.2
        tint = np.stack([np.cos(hue - k) for k in (0, 2.1, 4.2)], -1)
        rgb += gleam[..., None] * (78 + 62 * tint)
    # The mirror band, the clear middle and the hole.
    rgb = np.where((r < .39)[..., None], rgb * .82 + 30, rgb)
    rgb = np.where((r < .305)[..., None], 118 + (rgb - 150) * .3, rgb)
    for edge, depth in ((.39, 70), (.305, 90), (.275, 40), (.985, 50)):
        rgb -= (np.exp(-((r - edge) / .0035) ** 2) * depth)[..., None]
    alpha = soft(1) * (1 - soft(.125)) * np.where(r < .305, .86, 1)
    low, _ = flat(thick)
    rim = step(1 - low, -.004, .004) * (1 - soft(1))
    edge = np.stack([90 + 90 * np.exp(-((xx - w * p) / 300) ** 2) for p in (.3, .32, .36)], -1)
    total = np.maximum(alpha, rim)
    save("disc", np.where((rim > alpha)[..., None], edge, rgb), total)

def bay():
    defs = "".join([grad("back", [(0, "#0b0b0c"), (.2, "#232426"), (.75, "#1a1b1d"), (1, "#0a0a0b")]), grad("steel", [(0, "#8d9094"), (.3, "#5d6064"), (1, "#3b3d41")]),
                    grad("mouth", [(0, "#000"), (.6, "#050506"), (1, "#2a2a2c")]), blur("b2", 2.2), blur("b9", 10)])
    scale = 1848 / W  # Plate draws 1848 wide
    r = lambda x0, y0, x1, y1, q, a: f'<rect x="{x0}" y="{y0}" width="{x1 - x0}" height="{y1 - y0}" rx="{q}" {a}/>'
    screw = lambda x, y: f'<circle cx="{x}" cy="{y + 2}" r="15" fill="#000" opacity=".6"/><circle cx="{x}" cy="{y}" r="13" fill="url(#steel)" stroke="#0a0a0b"/><path d="M{x - 8} {y - 6}L{x + 8} {y + 6}M{x + 6} {y - 8}L{x - 6} {y + 8}" stroke="#141416" stroke-width="3.500"/>'
    o = [r(0, 0, W, H, 0, 'fill="url(#back)"'), r(60, 34, W - 60, 330, 10, 'fill="#2b2d30" stroke="#0a0a0b" stroke-width="3"'), r(62, 36, W - 62, 39, 0, 'fill="#fff" opacity=".12"'),
         r(216, SLOT - 17, W - 216, SLOT + 21, 19, 'fill="#000" filter="url(#b2)"'), r(222, SLOT - 13, W - 222, SLOT + 15, 14, 'fill="url(#mouth)" stroke="#5b5e63" stroke-width="2"'), r(240, SLOT - 2, W - 240, SLOT + 1, 1, 'fill="#3a3b3e"'),
         screw(110, 82), screw(W - 110, 82), screw(110, 286), screw(W - 110, 286),
         r(W - 196, SLOT + 78, W - 104, SLOT + 112, 9, 'fill="url(#steel)" stroke="#0a0a0b" stroke-width="2"'), path(text("EJECT", W - 180, W - 120, SLOT + 101, 13, "b"), 'fill="#101112"'),
         r(140, 226, 410, 262, 5, 'fill="#0c0c0d" stroke="#4a4c50" stroke-width="1.500"'), "".join(r(150 + i * 14.4, 234, 158 + i * 14.4, 254, 1, 'fill="#c9a24a"') for i in range(18)),
         r(0, 340, W, H, 0, 'fill="#000" opacity=".45"'), r(0, -20, W, 24, 0, 'fill="#000" filter="url(#b9)" opacity=".9"')]
    plate = Plate(OUT, round(H * scale), defs)
    rgb = plate.drawn(f'<g transform="scale({scale})">{"".join(o)}</g>', mode="RGBA")[..., :3]
    rgb = rgb + plate.grain(4, .7, 1.6)[..., None]
    Image.fromarray(rgb.round().clip(0, 255).astype("uint8")).resize((W, H), Image.LANCZOS).save(OUT / "bay.jpg", quality=88, optimize=True)

if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    disc(); bay()
