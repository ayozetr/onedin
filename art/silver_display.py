"""The silver faceplate's display, measured on its photographs. Same 1848x560 units."""
import math
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen

HERE = Path(__file__).parent
CELLS, LEFT, TOP, PITCH = 11, 765.6, 165.6, 63.9
SCALE, SLANT, TALL, WIDE = 1 / 4.5, .16, 315, 200
FONT = TTFont(HERE / "fonts" / "BarlowCondensed-SemiBold.ttf")

# ---- characters: outlines in a 200x315 box, before slanting; the right half mirrors the left one
_A = [(12, 0), (188, 0), (170, 30), (140, 40), (118, 37), (100, 27), (82, 37), (60, 40), (30, 30)]
_F = [(0, 14), (11, 8), (26, 32), (37, 62), (40, 90), (40, 136), (0, 151)]
_G = [(5, 157), (30, 142), (55, 138), (80, 145), (94, 157), (80, 170), (55, 176), (30, 172)]
_H = [(29, 31), (57, 42), (78, 86), (97, 146), (66, 122), (50, 80)]
_I = [(87, 45), (100, 35), (113, 45), (109, 128), (100, 145), (91, 128)]
def _x(p): return [(WIDE - x, y) for x, y in reversed(p)]
def _y(p): return [(x, TALL - y) for x, y in reversed(p)]
SEGMENTS = [_A, _x(_F), _y(_x(_F)), _y(_A), _y(_F), _F, _G, _x(_G), _H, _I, _x(_H), _y(_H), _y(_x(_H)), _y(_I)]

def poly(points): return "M" + "L".join(f"{x:.2f} {y:.2f}" for x, y in points) + "Z"

def segment(points):
    return poly([((x + SLANT * (TALL - y)) * SCALE, y * SCALE) for x, y in points])

def at(curve, t):
    """A point on a line of points, `t` from 0 to 1, evenly by index, rounded off (Catmull-Rom)."""
    n = len(curve) - 1; f = min(max(t, 0), 1) * n; i = min(int(f), n - 1); f -= i
    p = [curve[min(max(j, 0), n)] for j in (i - 1, i, i + 1, i + 2)]
    return tuple(.5 * (2 * b + (c - a) * f + (2 * a - 5 * b + 4 * c - d) * f * f + (3 * b - a - 3 * c + d) * f ** 3) for a, b, c, d in zip(*p))

def grid(points, x0, y0, k): return [(x0 + x / k, y0 + y / k) for x, y in points]

# ---- the spectrum: 8 leaning bars of 10 steps, each step 3 lines
BANDS, STEPS, LINES = 8, 10, 3
def bar_edges(band, t):
    k = band / (BANDS - 1)
    lean = (1 - (1 - t) ** (2.5 - .8 * k)) * (120 + 200 * k)
    left = 240 + 253 * band + lean
    width = (185 - 40 * k) + (68 - 12 * k) * t
    return 740 + left / 4.5, 740 + (left + width) / 4.5
def bar_step(band, step):
    """From the bottom up."""
    d, rows = "", STEPS * LINES
    for line in range(LINES):
        row = rows - 1 - step * LINES - line
        t0, t1 = row / rows, (row + .78) / rows
        (a, b), (c, e) = bar_edges(band, t0), bar_edges(band, t1)
        y0, y1 = 257.5 + 96 * t0, 257.5 + 96 * t1
        d += poly([(a, y0), (b, y0), (e, y1), (c, y1)])
    return d

# ---- fans of fins beside the bars, filled from the bottom
ARC = grid([(222, 156), (340, 184), (445, 216), (560, 260), (660, 300), (760, 346), (850, 398), (930, 460), (990, 530), (1035, 606), (1056, 690), (1050, 780), (1020, 866), (972, 930), (925, 988)], 500, 145, 4.8)
GREEN_IN = grid([(800, 318), (905, 385), (985, 460), (1045, 540), (1085, 620), (1100, 700), (1095, 780), (1070, 860), (1030, 930), (980, 1000)], 500, 145, 4.8)
GREEN_OUT = grid([(815, 312), (930, 385), (1030, 470), (1105, 560), (1160, 650), (1188, 740), (1196, 820), (1190, 890), (1178, 950), (1160, 1002)], 500, 145, 4.8)
WHITE_IN = grid([(1142, 442), (1210, 520), (1262, 605), (1288, 690), (1294, 770), (1290, 850), (1270, 930), (1235, 1002)], 500, 145, 4.8)
WHITE_OUT = grid([(1150, 440), (1250, 520), (1335, 605), (1395, 690), (1430, 780), (1446, 860), (1452, 930), (1450, 1002)], 500, 145, 4.8)
def fan(inner, outer, count):
    fins = []
    for i in range(count):
        a, b = 1 - (i + .62) / count, 1 - i / count
        fins.append(poly([at(inner, a), at(outer, a), at(outer, b), at(inner, b)]))
    return fins
GREEN, WHITE = fan(GREEN_IN, GREEN_OUT, 24), fan(WHITE_IN, WHITE_OUT, 24)

def wedge():
    """The green one at the right, from its tip."""
    out = []
    for i in range(32):
        x0 = 1364 + i * 5; x1 = x0 + 3.7
        low = lambda x: 257.5 + 32 * ((x - 1362) / 162) ** 1.7
        out.append(poly([(x0, 256), (x1, 256), (x1, low(x1) + .6), (x0, low(x0) + .6)]))
    return out

def dial_ticks():
    """The gauge at the left, clockwise from its lower left end."""
    out, (cx, cy, r0, r1) = [], (623.5, 277, 35.5, 58)
    n = 31
    for i in range(n):
        a = math.radians(176 + i * 273 / (n - 1) * .99)
        w = math.radians(3.1)
        out.append(poly([(cx + r * math.cos(b), cy + r * math.sin(b)) for r, b in ((r0, a - w), (r1, a - w * .9), (r1, a + w * .9), (r0, a + w))]))
    return out
DOTS = [(600.6, 230), (649.8, 231.5), (556.5, 273), (689.3, 290.5), (634, 349.5)]

def label(s, x, y, size, slant=0.0, stretch=1.0, anchor=0.0, track=0.0):
    gs, cmap, k = FONT.getGlyphSet(), FONT.getBestCmap(), size / FONT["head"].unitsPerEm
    adv = [gs[cmap[ord(c)]].width * k * stretch + track for c in s]
    x -= anchor * (sum(adv) - track)
    pen = SVGPathPen(gs, ntos=lambda v: f"{v:.2f}")
    for c, a in zip(s, adv):
        gs[cmap[ord(c)]].draw(TransformPen(pen, (k * stretch, 0, k * slant, -k, x, y))); x += a
    return pen.getCommands()

LABELS = {
    "loud": label("LOUD", 554, 217, 21, stretch=1.12, anchor=.5), "mute": label("MUTE", 554, 236, 21, stretch=1.12, anchor=.5),
    "rep": label("REP", 1505, 180, 18, .2, 1.1, .5), "rand": label("RAND", 1496, 216, 18, .2, 1.1, .5),
}
GHOST_LABELS = [label("LOCAL", 624, 278, 20, stretch=1.1, anchor=.5), label("MONO", 624, 296, 20, stretch=1.1, anchor=.5),
                label("TP", 1285, 281, 17, stretch=1.1, anchor=.5), label("AF", 1304, 296, 18, stretch=1.15, anchor=.5), label("PTY", 1328, 313, 17, stretch=1.1, anchor=.5),
                label("EON", 1343, 333, 17, stretch=1.1, anchor=.5), label("TA", 1354, 351, 17, stretch=1.1, anchor=.5)]
DISC = (1469, 306)

def circle(x, y, r): return f'<circle cx="{x:.2f}" cy="{y:.2f}" r="{r}"/>'
def path(d, extra=""): return f'<path d="{d}" {extra}/>'

def characters():
    return "".join(f'<g transform="translate({LEFT + i * PITCH:.2f} {TOP})">' + "".join(path(segment(s)) for s in SEGMENTS) + "</g>" for i in range(CELLS))

def changer():
    ring = lambda x, y, r: f'<circle cx="{x}" cy="{y}" r="{r}"/>'
    return ('<g fill="none" stroke-width="2">' + path("M1371 278H1391L1386 288L1391 301H1371Z") + ring(1412, 292, 13) + ring(1412, 292, 5) + ring(*DISC, 13.5) + ring(*DISC, 5)
            + "".join(path(f"M{1420 + i * 6} 280Q{1430 + i * 6} 292 {1420 + i * 6} 304") for i in range(3)) + "</g>"
            + '<rect x="1406" y="315" width="12" height="11" stroke="none"/><rect x="1423" y="315" width="12" height="11" stroke="none"/>')

def dark_parts():
    """What an unlit display barely shows."""
    return f'<g fill="#262830">{characters()}{"".join(path(l) for l in GHOST_LABELS)}{"".join(path(l) for l in LABELS.values())}</g>'

def arc_ticks():
    n = 62; out = []
    for i in range(n):
        t = (i + .1) / n; u = (i + .8) / n
        def side(v, o):
            (x0, y0), (x1, y1) = at(ARC, v - .004), at(ARC, v + .004); l = math.hypot(x1 - x0, y1 - y0) or 1
            x, y = at(ARC, v); w = o * (3.1 if .06 < v < .95 else 2.2); return x + (y1 - y0) / l * w - .35 * w, y - (x1 - x0) / l * w
        out.append(poly([side(t, 1), side(u, 1), side(u, -1), side(t, -1)]))
    return "".join(out)

def steady_parts():
    """What is on whenever the radio is: the unlit segments seen in its own light, and the parts that never change."""
    soft = '<filter id="s" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="5"/></filter><filter id="t" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="2.4"/></filter>'
    bars = "".join(path(bar_step(b, s)) for b in range(BANDS) for s in range(STEPS))
    needle = "M1313 269L1396 327"
    arc = path(arc_ticks())
    dots = "".join(circle(x, y, 4) for x, y in DOTS)
    return (f'<defs>{soft}<linearGradient id="c" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5d7a72"/><stop offset=".5" stop-color="#75747c"/><stop offset="1" stop-color="#83768a"/></linearGradient>'
            '<linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2440c0"/><stop offset="1" stop-color="#1d2f85"/></linearGradient></defs>'
            f'<g fill="url(#c)" opacity=".42">{characters()}</g>'
            f'<g fill="url(#b)" opacity=".62">{bars}</g>'
            f'<g fill="#0f6b45" opacity=".8">{"".join(map(path, GREEN))}{"".join(map(path, wedge()))}</g>'
            f'<g fill="#77747c" opacity=".7">{"".join(map(path, WHITE))}{"".join(map(path, dial_ticks()))}{"".join(map(path, GHOST_LABELS))}{path(LABELS["loud"])}{path(LABELS["mute"])}</g>'
            f'<g fill="#0f6b45" opacity=".8">{path(LABELS["rep"])}{path(LABELS["rand"])}</g>'
            f'<g fill="#777" stroke="#777" opacity=".55">{changer()}</g>'
            f'<g fill="#21e08a" filter="url(#s)" opacity=".75">{arc}</g><g fill="#48f0a4">{arc}</g>'
            f'<g fill="#fff" filter="url(#t)" opacity=".7">{dots}<path d="{needle}" stroke="#fff" stroke-width="5"/></g><g fill="#fff">{dots}</g>'
            f'<path d="{needle}" stroke="#fff" stroke-width="3.6" stroke-dasharray="9 1.2"/>')

def write_shapes():
    """For the parts the program lights up."""
    src = HERE.parent / "src" / "ui" / "silver_shapes.rs"
    def table(name, doc, items, kind="&str"):
        return f"/// {doc}\npub const {name}: [{kind}; {len(items)}] = [\n" + "".join(f'    "{i}",\n' for i in items) + "];\n\n"
    text = "// Generated by art/silver.py; do not edit.\n\n"
    text += table("SEGMENTS", "Outlines of the 14 segments, relative to a character's top left corner.", [segment(s) for s in SEGMENTS])
    text += table("GREEN", "Fins of the green fan, from the bottom.", GREEN) + table("WHITE", "Fins of the white fan, from the bottom.", WHITE)
    text += table("WEDGE", "Pieces of the green wedge, from its tip.", wedge()) + table("DIAL", "Ticks of the gauge, clockwise.", dial_ticks())
    text += f"/// The spectrum's bars: each one's steps, from the bottom.\npub const BARS: [[&str; {STEPS}]; {BANDS}] = [\n" + "".join("    [\n" + "".join(f'        "{bar_step(b, s)}",\n' for s in range(STEPS)) + "    ],\n" for b in range(BANDS)) + "];\n\n"
    text += f"pub const CELLS: usize = {CELLS};\npub const LEFT: f32 = {LEFT};\npub const TOP: f32 = {TOP};\npub const PITCH: f32 = {PITCH};\n"
    src.write_text(text)
    marks = "// Generated by art/silver.py; do not edit.\n\nexport global Marks {\n" + "".join(f'    out property <string> {k}: "{v}";\n' for k, v in LABELS.items()) + "}\n"
    (HERE.parent / "ui" / "silver_marks.slint").write_text(marks)
