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

def spectrum(nm):
    """The colour of light of this wavelength; none beyond what is seen."""
    bump = lambda centre, width, force: force * np.exp(-((nm - centre) / width) ** 2)
    return np.stack([bump(605, 48, 1) + bump(440, 24, .32), bump(540, 44, .92), bump(458, 34, 1)], -1)

def disc(name, lamps):
    """1218x376, of which the last 10 rows are its edge; drawn twice as large. Its tracks split the light of each
    lamp as real ones do: they are 1600 nm apart."""
    w, h, thick = 2436, 732, 20
    yy, xx = np.mgrid[0:h + thick, 0:w] + .5
    x, y = (xx - w / 2) / (w / 2), (yy - h / 2) / (h / 2)
    r, a = np.hypot(x, y), np.arctan2(y, x)
    soft = lambda edge, width=.004: step(edge - r, -width, width)
    unit = lambda v: v / np.linalg.norm(v, axis=-1, keepdims=True)
    # The disc lies on the ground, x to the right and z towards the driver, whose eye is above and in front.
    spot = np.stack([x, np.zeros_like(x), y], -1)
    eye = unit(np.array([0, 1.25, 3.9]) - spot)
    out = np.stack([np.cos(a), np.zeros_like(a), np.sin(a)], -1); along = np.stack([-np.sin(a), np.zeros_like(a), np.cos(a)], -1)
    shine, sheen = np.zeros(x.shape + (3,)), np.zeros_like(x)
    # A lamp is as large as a window: many points in a row.
    for at, force, wide in ((np.array(p) + q * np.array(to), f * u, wide) for p, to, f, wide in lamps for q, u in ((-1, .18), (-.5, .28), (0, .34), (.5, .28), (1, .18))):
        half = unit(at - spot) + eye
        across, track = (half * out).sum(-1), (half * along).sum(-1)
        streak = np.exp(-(track / wide) ** 2)
        for order in (1, 2, 3):
            shine += force / order ** .6 * streak[..., None] * spectrum(np.abs(across) * 1600 / order)
        sheen += force * np.exp(-(track / (wide * 1.7)) ** 2)
    # Bare metal pressed in circles mirrors the car in spokes.
    spokes = np.interp(a % np.pi, np.array([0, .30, .62, .95, 1.35, 1.75, 2.10, 2.45, 2.80, np.pi]), [.95, 1.12, .82, .62, .70, .58, .74, 1.16, 1.02, .95])
    spokes = gaussian_filter(spokes, 5)
    base = np.array([148, 152, 159]) * (spokes - .07 * y)[..., None]
    data = base * (1 - .45 * shine.max(-1).clip(0, 1))[..., None] + 158 * (shine * .92 + .08 * shine.mean(-1, keepdims=True)).clip(0, 1.25) + (30 * sheen)[..., None]
    # The mirror band, without tracks, and the middle of clear plastic.
    mirror = base * 1.10 + (70 * sheen)[..., None]
    clear = np.array([120, 128, 138]) * (.75 + .25 * np.cos(2 * a + .4))[..., None] + (130 * sheen)[..., None]
    rgb = np.where((r < .39)[..., None], mirror, data)
    rgb = np.where((r < .335)[..., None], clear, rgb)
    line = lambda edge, depth, width=.0032: (np.exp(-((r - edge) / width) ** 2) * depth)[..., None]
    # Each ring has a dark side and a lit one.
    lit = (.55 - .45 * y / np.maximum(r, .01))[..., None]
    for edge, depth in ((.39, 60), (.335, 85), (.285, 75), (.262, 40), (.978, 48)):
        rgb = rgb - line(edge, depth) + line(edge + .006, depth * 1.3) * lit
    rgb = rgb + line(.995, 120, .005) * lit + line(.132, 110, .006) * (1.1 - lit)
    alpha = soft(1) * (1 - soft(.125)) * np.where(r < .335, .84 + .14 * np.exp(-((r - .273) / .02) ** 2), np.where(r > .982, .9, 1))
    low = np.hypot(x, (yy - thick - h / 2) / (h / 2))
    rim = step(1 - low, -.004, .004) * (1 - soft(1))
    edge = np.stack([84 + 150 * np.exp(-((xx - w * p) / 190) ** 2) + 70 * np.exp(-((xx - w * (p + .42)) / 120) ** 2) for p in (.29, .32, .36)], -1)
    save(name, np.where((rim > alpha)[..., None], edge, rgb), np.maximum(alpha, rim))

def shadow():
    """What the disc keeps from the light, soft at its edge; a quarter of its size."""
    yy, xx = np.mgrid[0:120, 0:340] + .5
    r = np.hypot((xx - 170) / 152, (yy - 60) / 44)
    a = gaussian_filter((r < 1).astype(float), 5) * 255
    Image.fromarray(np.dstack([np.zeros((120, 340, 3)), a]).round().astype("uint8"), "RGBA").save(OUT / "shadow.png", optimize=True)

def bay():
    defs = "".join([grad("back", [(0, "#0b0b0c"), (.2, "#232426"), (.75, "#1a1b1d"), (1, "#0a0a0b")]), grad("steel", [(0, "#8d9094"), (.3, "#5d6064"), (1, "#3b3d41")]),
                    blur("b2", 2.2), blur("b9", 10),
                    grad("plate", [(0, "#46494e"), (.10, "#36383c"), (.55, "#2c2e31"), (1, "#212326")]), grad("bezel", [(0, "#0c0c0d"), (.5, "#34363a"), (1, "#9a9da2")]), grad("felt", [(0, "#1a1a1c"), (.5, "#2a2a2d"), (1, "#0d0d0e")]), grad("gold", [(0, "#8a6a24"), (.35, "#f3d684"), (.6, "#cfa646"), (1, "#7d5e1d")])])
    scale = 1848 / W  # Plate draws 1848 wide
    r = lambda x0, y0, x1, y1, q, a: f'<rect x="{x0}" y="{y0}" width="{x1 - x0}" height="{y1 - y0}" rx="{q}" {a}/>'
    screw = lambda x, y: f'<circle cx="{x}" cy="{y + 2}" r="15" fill="#000" opacity=".6"/><circle cx="{x}" cy="{y}" r="13" fill="url(#steel)" stroke="#0a0a0b"/><path d="M{x - 8} {y - 6}L{x + 8} {y + 6}M{x + 6} {y - 8}L{x - 6} {y + 8}" stroke="#141416" stroke-width="3.500"/>'
    round_ = lambda x, y, q, a: f'<circle cx="{x}" cy="{y}" r="{q}" {a}/>'
    print_ = lambda s, x0, x1, y, cap, tone="#8f9399", font="b": path(text(s, x0, x1, y, cap, font), f'fill="{tone}"')
    slits = lambda x0, x1: "".join(r(x, 206, x + 7, 300, 3.5, 'fill="#050506"') + r(x + 7, 209, x + 8.4, 297, 0, 'fill="#fff" opacity=".10"') for x in range(x0, x1, 19))
    o = [r(0, 0, W, H, 0, 'fill="url(#back)"'),
         # A pressed steel plate, screwed on.
         r(54, 30, W - 54, 336, 12, 'fill="#000" opacity=".8" filter="url(#b9)"'), r(60, 34, W - 60, 330, 10, 'fill="url(#plate)" stroke="#08080a" stroke-width="3"'), r(64, 36.5, W - 64, 38.5, 0, 'fill="#fff" opacity=".22"'), r(64, 326, W - 64, 328, 0, 'fill="#000" opacity=".5"'),
         r(186, 66, W - 186, 176, 16, 'fill="#000" opacity=".35"'), r(187, 68, W - 187, 178, 16, 'fill="none" stroke="#fff" stroke-width="1.500" opacity=".10"'),
         # The slot, with lips of felt that keep the dust out.
         r(210, SLOT - 21, W - 210, SLOT + 25, 21, 'fill="#000" filter="url(#b2)" opacity=".9"'), r(214, SLOT - 18, W - 214, SLOT + 20, 19, 'fill="url(#bezel)"'), r(222, SLOT - 12, W - 222, SLOT + 14, 13, 'fill="#030304"'),
         r(228, SLOT - 10, W - 228, SLOT, 5, 'fill="url(#felt)"'), r(228, SLOT + 3, W - 228, SLOT + 12, 5, 'fill="url(#felt)"'), r(236, SLOT, W - 236, SLOT + 3, 1, 'fill="#000"'),
         screw(110, 82), screw(W - 110, 82), screw(110, 286), screw(W - 110, 286),
         r(W - 204, SLOT + 76, W - 96, SLOT + 116, 11, 'fill="#000" opacity=".7" filter="url(#b2)"'), r(W - 196, SLOT + 78, W - 104, SLOT + 112, 9, 'fill="url(#steel)" stroke="#0a0a0b" stroke-width="2"'), r(W - 192, SLOT + 80, W - 108, SLOT + 82, 1, 'fill="#fff" opacity=".45"'), print_("EJECT", W - 180, W - 120, SLOT + 101, 13, "#101112"),
         round_(W - 236, SLOT + 95, 7, 'fill="#1c0605" stroke="#000" stroke-width="2"'), round_(W - 238, SLOT + 93, 2.2, 'fill="#ff8a7a" opacity=".6"'),
         # Where the faceplate connects.
         r(134, 218, 416, 270, 7, 'fill="#000" opacity=".6" filter="url(#b2)"'), r(140, 224, 410, 264, 5, 'fill="#0c0c0d" stroke="#55575c" stroke-width="1.500"'), "".join(r(150 + i * 14.4, 232, 158.6 + i * 14.4, 256, 1.5, 'fill="url(#gold)"') for i in range(18)),
         # The sticker every such plate has.
         r(430, 205, 780, 303, 5, 'fill="#000" opacity=".5" filter="url(#b2)"'), r(430, 203, 780, 300, 5, 'fill="#c9cacb"'), r(430, 203, 780, 228, 5, 'fill="#e4b52c"'), print_("CLASS 1 LASER PRODUCT", 454, 756, 222, 12, "#17181a"),
         print_("COMPACT DISC PLAYER", 444, 626, 250, 10, "#222428"), print_("DC 14.4 V   NEGATIVE GROUND", 444, 654, 268, 8.5, "#33353a", "r"), print_("DO NOT OPEN WHEN A DISC IS IN", 444, 660, 286, 8.5, "#33353a", "r"),
         "".join(r(682 + x, 240, 682 + x + q, 290, 0, 'fill="#17181a"') for x, q in ((0, 3), (6, 2), (11, 5), (19, 2), (24, 3), (31, 6), (40, 2), (45, 2), (50, 5), (58, 3), (64, 2), (69, 6), (78, 3))),
         slits(957, 1420),
         r(0, 340, W, H, 0, 'fill="#000" opacity=".45"'), r(0, -20, W, 24, 0, 'fill="#000" filter="url(#b9)" opacity=".9"')]
    plate = Plate(OUT, round(H * scale), defs)
    rgb = plate.drawn(f'<g transform="scale({scale})">{"".join(o)}</g>', mode="RGBA")[..., :3]
    rgb = rgb + plate.grain(4, .7, 2.2)[..., None]
    Image.fromarray(rgb.round().clip(0, 255).astype("uint8")).resize((W, H), Image.LANCZOS).save(OUT / "bay.jpg", quality=88, optimize=True)

if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    # The same lamps, seen from where the disc is in the hand and from where it is in the slot.
    disc("disc", (((-2.4, 2.2, -1.9), (.5, .5, .5), 1.1, .17), ((2.4, 2.8, -1.6), (.5, -.5, .6), 1, .15), ((-3.4, 1.6, 1.6), (.4, .3, .6), .55, .10), ((3.2, 1.5, 1.9), (.3, .3, .7), .6, .11)))
    disc("near", (((-1.5, 2.2, -2.5), (.5, .5, .5), 1.1, .17), ((3.0, 2.8, -.7), (.5, -.5, .6), 1, .15), ((-3.8, 1.6, .7), (.4, .3, .6), .55, .10), ((2.6, 1.5, 2.6), (.3, .3, .7), .6, .11)))
    shadow(); bay()
