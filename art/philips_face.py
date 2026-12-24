"""The cassette radio's face (Philips DC480), traced over a photograph of a real one. Units: a 1848x562 grid."""
from silver_face import blur, grad, path, text

W, H = 1848, 562
WHITE, ORANGE, RED = "#ece9e1", "#ee8a3c", "#ff5b3d"
SLIDERS, TOP, BOTTOM = (94, 200, 312, 422, 535), 104, 204
KNOBS = ((151, 418), (481, 418))
WINDOW = (814, 48, 1551, 248)
PILLS = {"fm": (766, 55), "mw": (900, 55), "lw": (1037, 56), "loud": (1724, 58)}
ROUND = {"mono": 1374, "db": 1487, "mecr": 1592}
KEY_Y = 473

def rect(x0, y0, x1, y1, r=0, attrs=""): return f'<rect x="{x0}" y="{y0}" width="{x1 - x0}" height="{y1 - y0}" rx="{r}" {attrs}/>'
def circle(cx, cy, r, attrs=""): return f'<circle cx="{cx}" cy="{cy}" r="{r}" {attrs}/>'

DEFS = "".join([
    grad("rail", [(0, "#2b2b2a"), (.12, "#575755"), (.42, "#b9b7b1"), (.6, "#8a8984"), (.85, "#4b4b49"), (1, "#1a1a19")]),
    grad("railLeft", [(0, "#2f2f2e"), (.2, "#5d5d5a"), (.45, "#a3a19b"), (.7, "#6a6a66"), (1, "#51514e")]),
    grad("foot", [(0, "#50504d"), (.35, "#5e5e5a"), (.7, "#3a3a38"), (1, "#161615")]),
    grad("panel", [(0, "#565653"), (.5, "#50504d"), (1, "#4a4a47")]),
    grad("deck", [(0, "#4c4c49"), (1, "#3f3f3d")]),
    grad("stripe", [(0, "#c85a14"), (.25, "#ff8b2e"), (.6, "#f47a1e"), (1, "#a84a10")], 0, 0, 1, 0),
    grad("slot", [(0, "#0a0a0a"), (.16, "#232322"), (.5, "#4a4946"), (1, "#5b5a56")]),
    grad("slotSide", [(0, "#000", .8), (.3, "#000", .3), (.5, "#000", 0)], 0, 0, 1, 0),
    grad("cave", [(0, "#020203"), (.4, "#0b0c0f"), (.75, "#14161a"), (1, "#1d1f22")]),
    grad("wallL", [(0, "#101112"), (1, "#35352f")], 0, 0, 1, 0), grad("wallR", [(0, "#0c0d0e"), (1, "#2d2d2b")], 0, 0, 1, 0),
    grad("floor", [(0, "#0d0e10"), (1, "#3a3a37")]),
    grad("glass", [(0, "#1f1f1e"), (.06, "#141414"), (.55, "#0d0d0d"), (.72, "#191918"), (1, "#131312")]),
    grad("sheen", [(0, "#fff", .07), (.5, "#fff", .015), (1, "#fff", 0)], 0, 0, 1, 1),
    grad("band", [(0, "#1f1f1f"), (.5, "#3b3b3a"), (1, "#1a1a1a")]),
    grad("key", [(0, "#5a5a58"), (.12, "#2c2c2b"), (.5, "#1c1c1b"), (.9, "#121211"), (1, "#050505")]),
    grad("pill", [(0, "#1c1c1b"), (.16, "#6b6b68"), (.32, "#b9b8b3"), (.46, "#4b4b49"), (.7, "#1a1a19"), (1, "#050505")]),
    '<radialGradient id="ball" cx=".42" cy=".3" r=".75"><stop offset="0" stop-color="#fbfaf6"/><stop offset=".13" stop-color="#a5a4a0"/><stop offset=".34" stop-color="#40403e"/><stop offset=".7" stop-color="#111"/><stop offset="1" stop-color="#030303"/></radialGradient>',
    '<radialGradient id="cap" cx=".4" cy=".42" r=".72"><stop offset="0" stop-color="#4d4c49"/><stop offset=".45" stop-color="#242423"/><stop offset=".85" stop-color="#0c0c0c"/><stop offset="1" stop-color="#020202"/></radialGradient>',
    grad("shell", [(0, "#6c6d70"), (.06, "#46474a"), (.47, "#2f3033"), (.5, "#0c0c0d"), (.53, "#3e3f42"), (.94, "#27282a"), (1, "#0c0c0d")]),
    grad("paper", [(0, "#fffdf4"), (1, "#e9e3d2")]),
    f'<clipPath id="body">{rect(0, 0, W, H, 13)}</clipPath>',
    blur("b1", 1), blur("b2", 2.2), blur("b4", 4.5), blur("b9", 10),
])

def label(s, x0, x1, y, cap, weight=.45, **k):
    return path(text(s, x0, x1, y, cap, "o", **k), f'stroke-width="{weight}"')

def prints(white, orange, lit=False):
    """Everything printed; only what lies on the glass is lit from behind."""
    w = [label("STEREO", 722, 802, 406, 14.5), label("AUTOREVERSE", 1629, 1783, 410, 14.5)]
    for x, y, name in ((903, 316, "MW"), (1565, 316, "MW"), (908, 344, "LW"), (1571, 344, "LW"), (905, 406, "FM"), (1565, 406, "FM")):
        w.append(label(name, x, x + (45 if name == "MW" else 33 if name == "LW" else 38), y, 16.5))
    for s, c, y in [(s, c, 316) for s, c in (("520", 984), ("600", 1064), ("800", 1186), ("1000", 1263), ("1200", 1329), ("1600", 1440))] \
            + [(s, c, 344) for s, c in (("150", 1019), ("175", 1103), ("200", 1175), ("225", 1238), ("250", 1301), ("290", 1456))] \
            + [(s, c, 406) for s, c in (("87.5", 990), ("92", 1136), ("96", 1223), ("100", 1302), ("104", 1378), ("108", 1449))]:
        half = len(s.replace(".", "")) * 6.1 + (2 if "." in s else 0)
        w.append(label(s, c - half, c + half, y, 16.5))
    w += [label("kHz", 1490, 1530, 331, 16), label("MHz", 1480, 1529, 406, 14.5)]
    o = []
    if not lit:
        w += [label(s, a, b, 520, 15.5) for s, a, b in (("FM", 750, 784), ("MW", 876, 923), ("LW", 1021, 1055), ("db", 1470, 1502), ("ME/CR", 1555, 1630), ("LOUD", 1684, 1764))]
        w += [label("MONO", 1332, 1419, 520, 15.5), label("GRAPHIC EQUALIZER", 165, 454, 69, 18.5, .7)]
        w += [label(s, c - h, c + h, 249, 15) for s, c, h in zip(("60", "250", "1k", "3.5k", "10k"), SLIDERS, (13.5, 20, 11, 21.5, 17.5))]
        w += [label(s, a, b, 529, 15.5) for s, a, b in (("FAD", 44, 88), ("TUN", 212, 264), ("BAL", 368, 410), ("VOL", 540, 588))]
        o = [label(s, a, b, y, 13.5) for s, a, b, y in (("+12", 24, 56, 111), ("0", 37, 47, 163), ("-12", 26, 56, 211), ("dB", 582, 606, 109), ("0", 590, 600, 162), ("dB", 584, 608, 210),
                                                        ("OFF", 370, 410, 306), ("MAX", 540, 588, 306), ("R", 340, 351, 337), ("L", 349, 357, 527), ("F", 22, 31, 337), ("R", 26, 37, 527))]
        for y in (TOP, 156, BOTTOM):
            o += [f'<rect x="{a + 31}" y="{y - 1.6}" width="{b - a - 62}" height="3.200"/>' for a, b in zip(SLIDERS, SLIDERS[1:])]
    return f'<g fill="{white}" stroke="{white}">{"".join(w)}</g><g fill="{orange}" stroke="{orange}">{"".join(o)}</g>'

def mesh():
    """The dimples of the panel, but none under the words and the sliders."""
    keep = [(158, 44, 462, 76)] + [(c - 34, 68, c + 34, 254) for c in SLIDERS] + [(18, 92, 62, 116), (30, 144, 54, 168), (18, 194, 62, 216), (574, 92, 614, 114), (582, 144, 608, 168), (576, 194, 614, 216)]
    dots, y = [], 47.0
    while y < 262:
        x = 18.0
        while x < 628:
            if not any(a <= x <= c and b <= y <= d for a, b, c, d in keep): dots.append((x, y))
            x += 8.3
        y += 8.3
    return "".join(circle(f"{x:.1f}", f"{y + .9:.1f}", 2.5, 'fill="#85847e" opacity=".5"') + circle(f"{x:.1f}", f"{y:.1f}", 2.35, 'fill="#0e0e0d"') for x, y in dots)

def lever(cx, cy, angle):
    """The small levers behind the knobs."""
    return f'<g transform="translate({cx} {cy}) rotate({angle})">' + rect(-25, -19, 40, 23, 19, 'fill="#000" opacity=".5" filter="url(#b4)"') + rect(-25, -20, 40, 20, 19, 'fill="#0b0b0b" stroke="#000"') \
        + rect(-18, -16, 34, -9, 4, 'fill="#fff" opacity=".22" filter="url(#b1)"') + rect(-23, -4, 2, 4, 1.5, f'fill="{RED}"') + "</g>"

def pill(cx, half, cy=KEY_Y, ry=22):
    return rect(cx - half - 5, cy - ry - 5, cx + half + 5, cy + ry + 6, ry + 5, 'fill="#000"') + rect(cx - half - 4, cy - ry - 2, cx + half + 5, cy + ry + 6.5, ry + 5, 'fill="none" stroke="#8b8a84" stroke-width="1.200" opacity=".55"') \
        + rect(cx - half, cy - ry, cx + half, cy + ry, ry, 'fill="url(#pill)"') + rect(cx - half + 14, cy - 14, cx + half - 14, cy - 8, 3, 'fill="#fff" opacity=".35" filter="url(#b1)"')

def ball(cx, cy=KEY_Y, r=24):
    return circle(cx - 2, cy, r + 7, 'fill="#000"') + circle(cx, cy + 1, r + 5, 'fill="none" stroke="#8b8a84" stroke-width="1.200" opacity=".5"') + circle(cx, cy, r, 'fill="url(#ball)"')

EJECT = (694, 68, 804, 228)
WIND = ((1660, 76, 1735, 224), (1739, 76, 1814, 224))

def keys():
    x0, y0, x1, y1 = EJECT
    o = [rect(x0 - 6, y0 - 5, x1 + 14, y1 + 9, 24, 'fill="#000" filter="url(#b2)"'), rect(x0, y0, x1, y1, 20, 'fill="url(#key)"'), rect(x0 + 5, y0 + 4, x1 - 5, y1 - 5, 16, 'fill="none" stroke="#c9c8c2" stroke-width="2" opacity=".4" filter="url(#b1)"'),
         rect(x0 + 12, y0 + 5, x1 - 12, y0 + 11, 3, 'fill="#fff" opacity=".4" filter="url(#b1)"'),
         f'<g fill="none" stroke-linejoin="round" stroke-width="3.500"><g stroke="#000" transform="translate(0 -1.500)">{eject_mark()}</g><g stroke="#85847f">{eject_mark()}</g></g>']
    (a0, b0, _, b1), (_, _, a3, _) = WIND
    o += [rect(a0 - 14, b0 - 8, a3 - 8, b1 + 10, 20, 'fill="#000"'), rect(a0 - 8, b0 + 2, a3 + 9, b1 + 16, 20, 'fill="#000" opacity=".6" filter="url(#b4)"')]
    for x0, y0, x1, y1 in WIND:
        o += [rect(x0, y0, x1, y1, 14, 'fill="url(#key)"'), rect(x0 + 3, y0 + 3, x1 - 3, y1 - 4, 12, 'fill="none" stroke="#c9c8c2" stroke-width="2" opacity=".35" filter="url(#b1)"'), rect(x0 + 9, y0 + 3, x1 - 9, y0 + 9, 3, 'fill="#fff" opacity=".6" filter="url(#b1)"')]
    o.append(f'<g fill="#0a0a0a" stroke="#8d8c87" stroke-width="2" stroke-linejoin="round">{path(WIND_MARKS)}</g>')
    return "".join(o) + "".join(pill(*p) for p in PILLS.values()) + "".join(ball(x) for x in ROUND.values())

def eject_mark(): return '<path d="M717 140L749 118L781 140"/><path d="M717 151H781V157H717Z"/>'

WIND_MARKS = "M1692 124L1677 150L1692 176L1696 170L1688 150L1696 130ZM1717 124L1702 150L1717 176L1721 170L1713 150L1721 130ZM1757 124L1772 150L1757 176L1753 170L1761 150L1753 130ZM1782 124L1797 150L1782 176L1778 170L1786 150L1778 130Z"

def face():
    """Everything with the power off, but for what moves."""
    x0, y0, x1, y1 = WINDOW
    o = ['<g clip-path="url(#body)">', rect(0, 0, W, H, 0, 'fill="url(#panel)"'),
         rect(0, 0, 642, 38, 0, 'fill="url(#railLeft)"'), rect(0, 534, 642, H, 0, 'fill="url(#foot)"'), rect(0, 533, 642, 535, 0, 'fill="#73726d" opacity=".5"'),
         # the right half: its rail, the deck, the glass and the foot
         rect(658, 0, W, 36, 0, 'fill="url(#rail)"'), rect(658, 36, W, 272, 0, 'fill="url(#deck)"'), rect(658, 35, W, 38.5, 0, 'fill="#090909"'),
         rect(676, 46, 1824, 254, 14, 'fill="none" stroke="#111" stroke-width="3"'), rect(677.5, 48, 1825.5, 255.5, 14, 'fill="none" stroke="#7b7a75" stroke-width="1.300" opacity=".7"'),
         rect(658, 262, W, 264.5, 0, 'fill="#8a8984" opacity=".7"'), rect(658, 264.5, W, 272, 0, 'fill="#2b2b29"'), rect(658, 270.5, W, 272.5, 0, 'fill="#a5a49e" opacity=".75"'),
         rect(662, 273, 1834, 532, 3, 'fill="url(#glass)"'), rect(662, 273, 1834, 532, 3, 'fill="url(#sheen)"'),
         rect(967, 356, 1530, 383, 0, 'fill="url(#band)"'), rect(672, 430, 1826, 431.5, 0, 'fill="#3a3a38" opacity=".6"'),
         rect(658, 532, W, H, 0, 'fill="url(#foot)"'), rect(658, 531.5, W, 533.5, 0, 'fill="#8a8984" opacity=".6"'), rect(1834, 38, W, 532, 0, 'fill="#4a4a47"'), rect(1833, 272, 1835, 532, 0, 'fill="#0a0a0a"')]
    # the opening for the tape
    o += [rect(x0 - 2, y0 - 2, x1 + 2, y1 + 1, 6, 'fill="#070707"'), f'<clipPath id="open">{rect(x0, y0, x1, y1, 5)}</clipPath><g clip-path="url(#open)">', rect(x0, y0, x1, y1, 0, 'fill="url(#cave)"'),
          path(f"M{x0} {y0}L{x0 + 42} {y0 + 34}V{y1 - 52}L{x0} {y1}Z", 'fill="url(#wallL)"'), path(f"M{x1} {y0}L{x1 - 56} {y0 + 42}V{y1 - 48}L{x1} {y1}Z", 'fill="url(#wallR)"'),
          path(f"M{x0} {y1}L{x0 + 42} {y1 - 52}H{x1 - 56}L{x1} {y1}Z", 'fill="url(#floor)"'), rect(x0 + 42, y1 - 55, x1 - 56, y1 - 51, 0, 'fill="#6d6d6a" opacity=".55"'),
          "".join(rect(x0 + 44, y, x1 - 58, y + 1.2, 0, 'fill="#3d4046" opacity=".35"') for y in range(y0 + 118, y1 - 56, 5)), rect(x0, y0, x1, y0 + 26, 0, 'fill="#000" opacity=".6" filter="url(#b4)"'), "</g>",
          path(text("40 WATT SOUND MACHINE 480", 998, 1391, 152, 14.5, "o", slant=.24), 'fill="#d7d5ce"')]
    # the strip between the halves
    o += [rect(638, 0, 662, H, 0, 'fill="#0a0a0a"'), path(f"M641 4Q641 1 645 1H655Q659 1 659 4V{H - 4}Q659 {H} 655 {H}H645Q641 {H} 641 {H - 4}Z", 'fill="url(#stripe)"'), rect(643.5, 3, 646, H - 4, 1, 'fill="#ffd0a0" opacity=".5"')]
    o.append(mesh())
    for c in SLIDERS:
        o += [rect(c - 29, 76, c + 29, 233, 28, 'fill="#8b8a84" opacity=".7"'), rect(c - 29, 74, c + 29, 231, 28, 'fill="url(#slot)" stroke="#0b0b0b" stroke-width="1.500"'), rect(c - 29, 74, c + 29, 231, 28, 'fill="url(#slotSide)"')]
    # the wells of the knobs, and their shadows
    for cx, cy in KNOBS:
        o += [circle(cx + 12, cy + 12, 112, 'fill="#000" opacity=".55" filter="url(#b9)"')]
    o += [lever(30, 487, -38), lever(376, 352, 28)]
    for cx, cy in KNOBS:
        o += [circle(cx, cy, 110, 'fill="#080808"'), circle(cx, cy, 107, 'fill="none" stroke="#a8a7a1" stroke-width="1.800" opacity=".5"'), circle(cx, cy, 102, 'fill="#0d0d0d"')]
    o += [keys(), prints(WHITE, ORANGE), "</g>"]
    return "".join(o)

def lights():
    glass = prints("#ffe9c4", ORANGE, lit=True)
    return rect(880, 290, 1625, 420, 30, 'fill="#ff9a3c" opacity=".10" filter="url(#b9)"') + f'<g filter="url(#b4)" opacity=".75">{prints("#ff9f45", ORANGE, lit=True)}</g>' + glass

def key_shapes():
    return "".join(rect(*b, 18) for b in (EJECT, *WIND)) + "".join(rect(c - h, KEY_Y - 22, c + h, KEY_Y + 22, 22) for c, h in PILLS.values()) + "".join(circle(c, KEY_Y, 24) for c in ROUND.values())

def ring(cx, cy):
    """The ribbed edge of a knob, which is what turns."""
    ribs = "".join(f'<rect x="{cx - 2.6}" y="{cy - 101}" width="5.200" height="14" rx="2" fill="{"#4a4a47" if i % 2 else "#0a0a0a"}" transform="rotate({i * 4} {cx} {cy})"/>' for i in range(90))
    return circle(cx, cy, 99, 'fill="#1b1b1a"') + ribs

def cap(cx, cy):
    """The smooth top, seen a little from the left; its gleams stay put."""
    x, y = cx - 7, cy + 3
    return circle(x + 3, y + 2, 91, 'fill="#000" opacity=".8" filter="url(#b2)"') + circle(x, y, 89, 'fill="url(#cap)"') + circle(x, y, 87, 'fill="none" stroke="#e8e6e0" stroke-width="2" opacity=".35" filter="url(#b1)"') \
        + path(f"M{x - 66} {y - 42}Q{x - 40} {y - 78} {x + 4} {y - 80}Q{x - 34} {y - 66} {x - 56} {y - 36}Z", 'fill="#fff" opacity=".7" filter="url(#b2)"') + f'<ellipse cx="{x + 34}" cy="{y - 60}" rx="11" ry="7" fill="#fff" opacity=".85" filter="url(#b2)" transform="rotate(32 {x + 34} {y - 60})"/>' \
        + path(f"M{x + 66} {y + 38}Q{x + 40} {y + 74} {x} {y + 78}Q{x + 40} {y + 66} {x + 60} {y + 34}Z", 'fill="#fff" opacity=".25" filter="url(#b2)"')

def slider(cx, cy):
    shape = f"M{cx - 31} {cy}Q{cx - 31} {cy - 25} {cx} {cy - 25}Q{cx + 31} {cy - 25} {cx + 31} {cy}Q{cx + 31} {cy + 25} {cx} {cy + 25}Q{cx - 31} {cy + 25} {cx - 31} {cy}Z"
    return path(shape, 'fill="#000" opacity=".6" filter="url(#b4)" transform="translate(3 7)"') + path(shape, 'fill="url(#ball)"') + path(shape, 'fill="#0c0c0c" opacity=".55"') + f'<ellipse cx="{cx - 4}" cy="{cy - 15}" rx="17" ry="4" fill="#fff" opacity=".55" filter="url(#b1)"/>' \
        + rect(cx - 30.5, cy - 5, cx + 30.5, cy + 5, 1, f'fill="{RED}"') + rect(cx - 24, cy - 4, cx + 16, cy - 1, 1, 'fill="#ffc9b4" opacity=".7"')

def lines(cx):
    return "".join(rect(cx - 27, y - 1.3, cx + 27, y + 1.3, 0, f'fill="{RED}" opacity=".85"') for y in range(TOP, 226, 20))

# The tape, whose short end faces the driver: its end is 640x104, and above it lies its foreshortened side.
TAPE = (640, 104)

def tape_end():
    w, h = TAPE
    screws = "".join(circle(x, 52, 7, 'fill="#17181a" stroke="#77787b" stroke-width="1.200"') + rect(x - 4.5, 51, x + 4.5, 53, 0, 'fill="#8b8c8f"') for x in (18, w - 18))
    return rect(0, 0, w, h, 9, 'fill="url(#shell)"') + rect(3, 2, w - 3, 5, 2, 'fill="#fff" opacity=".35"') + screws + rect(36, 10, w - 36, h - 9, 5, 'fill="#000" opacity=".45"') + rect(36, 9, w - 36, h - 11, 5, 'fill="url(#paper)"')

def tape_side():
    """200 units deep, to be squeezed."""
    w, d = TAPE[0], 200
    reel = lambda y: "".join([f'<ellipse cx="{w / 2}" cy="{y}" rx="58" ry="20" fill="#f1efe8" stroke="#0b0b0b" stroke-width="5"/>', f'<ellipse cx="{w / 2}" cy="{y}" rx="30" ry="10" fill="#0b0b0b"/>'])
    return path(f"M18 0H{w - 18}L{w} {d}H0Z", 'fill="#3b3c3f"') + path(f"M60 14H{w - 60}L{w - 46} {d - 22}H46Z", 'fill="url(#paper)"') + path(f"M56 60H{w - 56}L{w - 53} 84H53Z", f'fill="{ORANGE}"') + rect(w / 2 - 130, 22, w / 2 + 130, d - 34, 18, 'fill="#1b1c1e" stroke="#0b0b0b" stroke-width="2"') + reel(58) + reel(130)
