"""The cassette radio's tape, drawn flat and then laid down before the driver, short end first. Units: the short end is 640 wide."""
import io, subprocess
import numpy as np
from PIL import Image
from philips_face import circle, rect
from silver_face import blur, grad, path, text

END = (640, 104)
LONG = 1004
# The far end of the side looks narrower, by this much on each side.
INSET = 24
HUBS = ((306, 290), (306, 714))
INK = "#3a3f55"

DEFS = "".join([
    grad("moulded", [(0, "#4b4c50"), (.5, "#3a3b3f"), (1, "#2e2f32")], 0, 0, 1, 0), grad("raised", [(0, "#54555a"), (.12, "#45464a"), (1, "#36373b")], 0, 0, 1, 0),
    grad("card", [(0, "#f3eedf"), (.5, "#fbf8ec"), (1, "#efe9d8")]), grad("smoke", [(0, "#fff", .22), (.35, "#fff", .03), (.6, "#fff", 0), (1, "#fff", .10)], 0, 0, 1, 1),
    grad("hub", [(0, "#ffffff"), (1, "#c9c7bf")], 0, 0, 1, 1), grad("wound", [(0, "#5a3a26"), (.5, "#3a2416"), (1, "#54351f")], 0, 0, 1, 1),
    grad("upper", [(0, "#86878b"), (.10, "#55565a"), (.9, "#3c3d41"), (1, "#1a1a1c")]), grad("lower", [(0, "#5b5c60"), (.12, "#3e3f43"), (.8, "#29292c"), (1, "#0d0d0e")]),
    grad("spine", [(0, "#fffdf3"), (.75, "#f3eedf"), (1, "#dcd5c2")]), blur("t2", 2), blur("t6", 6)])

def draw(body, w, h, times):
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w * times}" height="{h * times}"><defs>{DEFS}</defs>{body}</svg>'
    png = subprocess.run(["rsvg-convert", "--unlimited"], input=svg.encode(), capture_output=True, check=True).stdout
    return Image.open(io.BytesIO(png)).convert("RGBa")

def screw(x, y, r):
    return circle(x, y + 2, r + 2, 'fill="#0c0c0d" opacity=".8"') + circle(x, y, r, 'fill="#8d8f94"') + circle(x, y, r - 2, 'fill="#6b6d72"') + rect(x - r + 3, y - 1.8, x + r - 3, y + 1.8, 0, 'fill="#151516"') + rect(x - 1.8, y - r + 3, x + 1.8, y + r - 3, 0, 'fill="#151516"')

def hub(x, y):
    teeth = "".join(f'<rect x="{x - 6}" y="{y - 46}" width="12" height="20" rx="3" fill="url(#hub)" transform="rotate({i * 60 + 14} {x} {y})"/>' for i in range(6))
    return circle(x, y, 60, 'fill="#0a0a0b"') + circle(x, y, 57, 'fill="url(#hub)"') + circle(x, y, 44, 'fill="#070708"') + teeth

def flat():
    """The side with the label, its near end at the bottom."""
    w, h = END[0], LONG
    (x, far), (_, near) = HUBS
    window = rect(x - 84, far - 100, x + 84, near + 100, 84, "")
    turns = lambda y, r: circle(x, y, r, 'fill="url(#wound)"') + "".join(circle(x, y, q, 'fill="none" stroke="#7a5236" stroke-width="1.500" opacity=".5"') for q in range(70, r, 9))
    o = [rect(0, 0, w, h, 16, 'fill="#1a1a1c"'), rect(3, 3, w - 3, h - 2, 14, 'fill="url(#moulded)"'), rect(7, 6, 11, h - 6, 2, 'fill="#fff" opacity=".28"'),
         # The thicker part, where the heads reach the tape.
         path(f"M{w - 4} 176L{w - 92} 204V{h - 204}L{w - 4} {h - 176}Z", 'fill="#0c0c0d" opacity=".7" filter="url(#t6)"'), path(f"M{w - 4} 182L{w - 88} 208V{h - 208}L{w - 4} {h - 182}Z", 'fill="url(#raised)" stroke="#18181a" stroke-width="2"'),
         "".join(circle(w - 44, y, r, 'fill="#050506" stroke="#6a6b70" stroke-width="2"') for y, r in ((268, 15), (384, 11), (h - 384, 11), (h - 268, 15))),
         *(screw(a, b, 13) for a in (30, w - 30) for b in (34, h - 34)), screw(w - 44, h / 2, 13),
         # The label, stuck on with its corners cut round.
         rect(60, 58, w - 104, h - 56, 14, 'fill="#000" opacity=".5" filter="url(#t2)"'), rect(60, 56, w - 104, h - 60, 14, 'fill="url(#card)"'),
         "".join(rect(q, 134, q + 1.6, h - 122, 0, f'fill="{INK}" opacity=".32"') for q in (424, 456, 488)),
         path(text("A", 88, 120, 128, 40, "b"), f'fill="{INK}"'), path(text("C-90", 452, 516, 108, 22, "b"), f'fill="{INK}"'), path(text("NORMAL BIAS", 396, 516, h - 82, 16, "b"), f'fill="{INK}"'),
         # The window, with the tape wound behind it.
         f'<clipPath id="pane">{window}</clipPath>', rect(x - 90, far - 106, x + 90, near + 106, 90, 'fill="#fffef8"'), window.replace("/>", 'fill="#121214"/>'),
         f'<g clip-path="url(#pane)">{turns(near, 210)}{turns(far, 128)}{window.replace("/>", 'fill="url(#smoke)"/>')}</g>',
         window.replace("/>", 'fill="none" stroke="#0a0a0b" stroke-width="4"/>'), hub(x, far), hub(x, near)]
    return "".join(o)

def stripes():
    """The label's colour, in white, to be tinted."""
    return rect(144, 56, 184, LONG - 60, 0, 'fill="#fff"') + rect(192, 56, 202, LONG - 60, 0, 'fill="#fff"')

def lay(body, out, size=(960, 160), **how):
    """Lays a drawing of the side down in perspective."""
    w, h = size[0] * 2, size[1] * 2
    picture = draw(body, END[0], LONG, 3).resize((w, h), Image.BOX)
    inset = w * INSET / END[0]
    goal, start = [(inset, 0), (w - inset, 0), (w, h), (0, h)], [(0, 0), (w, 0), (w, h), (0, h)]
    rows, right = [], []
    for (x, y), (u, v) in zip(goal, start):
        rows += [[x, y, 1, 0, 0, 0, -u * x, -u * y], [0, 0, 0, x, y, 1, -v * x, -v * y]]; right += [u, v]
    save(picture.transform((w, h), Image.PERSPECTIVE, np.linalg.solve(rows, right), Image.BICUBIC).resize(size, Image.BOX), out, **how)

def save(picture, out, grain=1.6):
    a = np.asarray(picture, float).copy()
    a[..., :3] = a[..., :3] * 255 / np.maximum(a[..., 3:], 1)
    # Moulded plastic and paper are never quite even.
    a[..., :3] += np.random.default_rng(3).normal(size=a.shape[:2])[..., None] * grain
    Image.fromarray(a.round().clip(0, 255).astype("uint8"), "RGBA").save(out, optimize=True)

def end():
    w, h = END
    ribs = "".join(rect(x, 14, x + 2.4, 42, 1, 'fill="#17171a" opacity=".8"') + rect(x + 2.4, 14, x + 3.6, 42, 0, 'fill="#8a8b90" opacity=".35"') for s in (9, w - 31) for x in range(s, s + 22, 6))
    return "".join([rect(0, 0, w, h, 8, 'fill="#0b0b0c"'), rect(1, 0, w - 1, 54, 8, 'fill="url(#upper)"'), rect(1, 51, w - 1, h - 1, 8, 'fill="url(#lower)"'), rect(1, 46, w - 1, 51, 0, 'fill="#3c3d41"'), rect(0, 50.5, w, 53, 0, 'fill="#060607"'),
        rect(5, 1.5, w - 5, 4, 1.2, 'fill="#fff" opacity=".5"'), ribs, rect(33, 8, w - 33, h - 7, 6, 'fill="#000" opacity=".5" filter="url(#t2)"'), rect(36, 9, w - 36, h - 11, 4, 'fill="url(#spine)"'),
        rect(37, 9.5, w - 37, 11, 0, 'fill="#fff" opacity=".9"'), rect(84, 72, w - 50, 73.2, 0, f'fill="{INK}" opacity=".3"'),
        rect(47, 19, 75, 47, 4, f'fill="none" stroke="{INK}" stroke-width="2.200"'), path(text("A", 53, 69, 41.5, 17, "b"), f'fill="{INK}"'), path(text("C-90", 46, 76, 66, 9, "b"), f'fill="{INK}"')])

def make(out):
    lay(flat(), out / "side.png"); lay(stripes(), out / "stripes.png", grain=0)
    save(draw(end(), *END, 6).resize((END[0] * 2, END[1] * 2), Image.BOX), out / "end.png")
