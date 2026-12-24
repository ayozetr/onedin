"""The silver faceplate itself, traced over straightened photographs of a real one. Units: a 1848x560 grid."""
import math
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen

HERE = Path(__file__).parent
W, H = 1848, 560
FONTS = {k: TTFont(HERE / "fonts" / f"LiberationSans-{f}.ttf") for k, f in (("r", "Regular"), ("b", "Bold"))}
FONTS["s"] = TTFont(HERE / "fonts" / "LiberationSerif-BoldItalic.ttf")
FONTS["o"] = TTFont(HERE / "fonts" / "LibertinusSans-Regular.ttf")
FONTS["c"] = TTFont(HERE / "fonts" / "BarlowCondensed-Medium.ttf")
FONTS["w"] = TTFont(HERE / "fonts" / "Michroma-Regular.ttf")
FONTS["y"] = TTFont(HERE / "fonts" / "DejaVuSerif-Bold-subset.ttf")
CAP = {"o": FONTS["o"]["OS/2"].sCapHeight / FONTS["o"]["head"].unitsPerEm, "c": .7, "w": FONTS["w"]["OS/2"].sCapHeight / FONTS["w"]["head"].unitsPerEm, "y": .729}

def text(s, x0, x1, y, cap, font="r", slant=0.0, track=0.0, turn=0.0):
    """The outline of a text that fills x0 to x1 exactly, `cap` tall, standing on y; `turn` in degrees about its middle."""
    f = FONTS[font]; gs, cmap, k = f.getGlyphSet(), f.getBestCmap(), cap / CAP.get(font, 1409 / 2048) / f["head"].unitsPerEm
    def draw(pen, stretch, dx):
        x = dx
        for c in s:
            g = gs[cmap[ord(c)]]
            g.draw(TransformPen(pen, (k * stretch, 0, k * slant, k * 1.0, x, 0)))
            x += g.width * k * stretch + track * stretch
    b = BoundsPen(gs); draw(b, 1, 0); a0, _, a1, _ = b.bounds
    stretch = (x1 - x0 - 0) / (a1 - a0)
    b = BoundsPen(gs); draw(b, stretch, 0); a0 = b.bounds[0]
    pen = SVGPathPen(gs, ntos=lambda v: f"{v:.2f}")
    a = math.radians(turn); cx, cy = (x0 + x1) / 2, y - cap / 2
    m = (math.cos(a), math.sin(a), math.sin(a), -math.cos(a), cx + math.cos(a) * (x0 - a0 - cx) - math.sin(a) * (y - cy), cy + math.sin(a) * (x0 - a0 - cx) + math.cos(a) * (y - cy))
    draw(TransformPen(pen, m), stretch, 0)
    return pen.getCommands()

def grad(id, stops, x1=0, y1=0, x2=0, y2=1, user=False):
    u = ' gradientUnits="userSpaceOnUse"' if user else ""
    s = "".join(f'<stop offset="{o}" stop-color="{c}"' + (f' stop-opacity="{a[0]}"' if a else "") + "/>" for o, c, *a in stops)
    return f'<linearGradient id="{id}" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}"{u}>{s}</linearGradient>'

def blur(id, d): return f'<filter id="{id}" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="{d}"/></filter>'

DEFS = "".join([
    grad("metal", [(0, "#f1f0ee"), (.05, "#e4e3e1"), (.13, "#c6c4c2"), (.4, "#aaa8a6"), (.75, "#a09e9c"), (.93, "#b4b2b0"), (1, "#8a8886")], 0, 68, 0, 520, True),
    grad("sheen", [(0, "#fff", 0), (.25, "#fff", .16), (.5, "#000", .04), (.8, "#000", .12), (1, "#fff", .06)], 60, 90, 330, 500, True),
    grad("lip", [(0, "#1b1b1d"), (.35, "#58585a"), (.8, "#8d8c8b"), (1, "#5a5a5b")]),
    grad("glassTone", [(0, "#1c2137"), (.25, "#121627"), (.7, "#0d1020"), (1, "#141829")], 0, 110, 0, 490, True),
    grad("glassShine", [(0, "#8ea0d8", .16), (.3, "#8ea0d8", .05), (1, "#8ea0d8", 0)], 0, 108, 0, 170, True),
    grad("rail", [(0, "#ffffff"), (.35, "#e9e8e6"), (.75, "#b9b7b5"), (1, "#a19f9d")]),
    grad("arm", [(0, "#f2f1ef"), (.5, "#bcbab8"), (1, "#918f8d")], 210, 130, 330, 190, True),
    grad("rocker", [(0, "#aeaba6"), (.3, "#8f8b85"), (.65, "#75716b"), (1, "#8d8983")], 230, 160, 220, 440, True),
    grad("rockerEdge", [(0, "#fff", .9), (.5, "#fff", .45), (1, "#fff", .7)]),
    grad("collar", [(0, "#eeedeb"), (.25, "#b5b3b1"), (.55, "#8b8987"), (.8, "#b9b7b5"), (1, "#d9d8d6")], 250, 200, 440, 410, True),
    grad("knob", [(0, "#f7f6f4"), (.24, "#dcdad8"), (.5, "#a8a6a4"), (.76, "#d0cecc"), (1, "#8f8d8b")], 310, 205, 372, 402, True),
    grad("lens", [(0, "#8b8987"), (.22, "#7b7977"), (.25, "#8d8b89"), (.72, "#7e7c7a"), (.745, "#f3f2f0"), (1, "#c9c7c5")], 0, 249, 0, 367, True),
    grad("selKey", [(0, "#8b8882"), (.5, "#625f5a"), (1, "#484541")], 330, 420, 285, 485, True),
    grad("blueOff", [(0, "#7fa8e6"), (.12, "#4d7fcb"), (.5, "#3a69b4"), (.55, "#2f5aa1"), (1, "#4a7cc9")]),
    grad("blueOn", [(0, "#f3f7ff"), (.16, "#cfdeff"), (.5, "#b3c9ff"), (.56, "#a2bbfb"), (1, "#c9daff")]),
    grad("jet", [(0, "#4a4b50"), (.1, "#2b2c30"), (.45, "#17181b"), (.5, "#0b0b0d"), (1, "#17181a")]),
    grad("jetTop", [(0, "#fff", .95), (1, "#fff", .1)]),
    grad("crescentOff", [(0, "#2a3f7e"), (.5, "#1b2c60"), (1, "#22366f")], 0, 150, 0, 450, True),
    grad("crescentOn", [(0, "#1677f0"), (.25, "#0f8dfb"), (.6, "#12a2ff"), (1, "#18b4ff")], 0, 150, 0, 450, True),
    grad("silverType", [(0, "#ffffff"), (.5, "#d9d8d6"), (1, "#a9a7a5")]),
    grad("under", [(0, "#2a6dff", 0), (.5, "#2a6dff", .22), (1, "#1f7bff", .5)]),
    grad("fadeRight", [(0, "#4a63ff"), (.75, "#4a63ff"), (1, "#4a9bff", 0)], 440, 0, 1590, 0, True),
    grad("foot", [(0, "#8d8b89", 0), (.18, "#8d8b89"), (1, "#8d8b89")], 484, 0, 1100, 0, True),
    grad("in", [(0, "#000"), (1, "#fff")], 500, 0, 800, 0, True), f'<mask id="fadeIn" maskUnits="userSpaceOnUse" x="0" y="0" width="{W}" height="{H}"><rect width="{W}" height="{H}" fill="url(#in)"/></mask>',
    blur("b1", 1), blur("b2", 2.2), blur("b4", 4.5), blur("b9", 10),
])

FACE = "M59 92Q60 68 86 68H1762Q1780 69 1780 92Q1782 300 1771 486Q1769 519 1742 519H92Q64 518 61 486L65 445Q90 330 77 230Q61 160 59 92Z"
GLASS = "M455 142Q700 112 1100 109Q1500 108 1748 120Q1761 122 1762 138Q1770 310 1751 462Q1749 476 1736 477Q1540 490 1200 492Q800 490 575 464Q450 448 372 425Q330 330 352 172Q400 150 455 142Z"
CRESCENT = "M231 158Q112 235 112 318Q114 400 201 452L224 440Q144 390 144 318Q146 238 233 171Z"
ROCKER = "M234 172L269 197Q206 238 207 312Q210 372 277 415L226 437Q147 392 147 318Q149 238 234 172Z"
ARM = "M243 153Q275 132 311 119L330 165Q306 173 285 190Z"
LENS = "M263 277Q300 250 348 249Q396 250 433 277Q443 304 432 332Q396 366 348 367Q300 366 264 332Q253 304 263 277Z"
RIM = "M409 163Q540 166 640 222Q716 268 706 312Q694 352 640 383Q560 420 463 437"
SEL = "M315 416L364 436L304 484Q300 487 296 485L257 469Q250 465 255 458Z"
KEYS = {  # keys with a light in them: outline, then text and where it goes
    "band": ("M325 126Q370 100 414 94Q431 92 438 103L455 134Q441 139 425 142Q380 152 345 166Q336 168 331 160L320 137Q317 131 325 126Z", ("BAND", 346, 415, 143, 22, "b", 0, 0, -13)),
    "src": ("M383 443Q388 441 396 442L480 454Q489 456 487 463L481 497Q479 508 466 509Q410 506 368 491Q354 486 358 474Z", ("SOURCE", 378, 463, 497, 16.5, "b", 0, .4, 5)),
    "ta": ("M1751 197Q1756 197 1756 203L1754 245Q1753 251 1746 251Q1692 249 1657 233Q1649 228 1656 222Q1692 199 1751 197Z", ("TA", 1693, 1727, 236, 17, "b", 0, 1, 0)),
    "af": ("M1750 323Q1755 323 1755 329L1753 371Q1752 377 1745 377Q1690 375 1654 356Q1646 351 1653 345Q1690 325 1750 323Z", ("AF", 1692, 1726, 360, 17, "b", 0, 1, 0)),
}
BLACK = {  # black keys: left and right at the top, at the bottom, top, bottom
    "disp": (588, 630, 623, 580, 436, 474), "12": (669, 881, 868, 660, 436, 486), "34": (908, 1118, 1104, 895, 436, 491),
    "56": (1143, 1354, 1341, 1130, 436, 494), "3d": (1381, 1483, 1469, 1368, 437, 494), "pty": (1511, 1607, 1592, 1498, 437, 490),
}
OPEN = "M1648 117H1748Q1761 119 1762 132V156Q1762 164 1752 164H1666Q1658 164 1656 156Z"

def slab(a, b, c, d, t, u, r=7, inset=0.0):
    i = inset
    p = [(a + i * 1.2, t + i), (b - i, t + i), (c - i * 1.2, u - i), (d + i, u - i)]
    out = ""
    for n, q in enumerate(p):
        before, after = p[n - 1], p[(n + 1) % 4]
        def to(o):
            l = math.dist(q, o); k = min(r / l, .5); return q[0] + (o[0] - q[0]) * k, q[1] + (o[1] - q[1]) * k
        s, e = to(before), to(after)
        out += f'{"L" if out else "M"}{s[0]:.2f} {s[1]:.2f}Q{q[0]:.2f} {q[1]:.2f} {e[0]:.2f} {e[1]:.2f}'
    return out + "Z"

def path(d, extra=""): return f'<path d="{d}" {extra}/>'

def black_key(name):
    a, b, c, d, t, u = BLACK[name]
    p = slab(a, b, c, d, t, u); inner = slab(a, b, c, d, t, u, 5, 4.5)
    o = path(slab(a, b, c, d, t, u, 9, -3), 'fill="#04050a"') + path(p, 'fill="url(#jet)"') + path(p, 'fill="none" stroke="#5d606a" stroke-width="1"')
    o += path(inner, 'fill="#0e0f11" fill-opacity=".55" stroke="#3b3d44" stroke-width=".9"')
    # Light catches the upper edge.
    o += path(f"M{a+11} {t+7}H{b-9}L{b-11} {t+10.5}Q{(a+b)/2} {t+9} {a+10} {t+11}Z", 'fill="url(#jetTop)" opacity=".85"')
    if b - a > 150:
        for x in (a + 8, b - 13):
            for y in (t + 27, t + 34): o += f'<circle cx="{x - (y - t) * .24 + 2:.1f}" cy="{y}" r="1.4" fill="#7b7e88"/>'
    return o

def blue_key(name, on):
    d, words = KEYS[name]
    o = path(d, 'fill="#05070f" stroke="#05070f" stroke-width="6" stroke-linejoin="round"') if not on else path(d, 'fill="#5f86ff" filter="url(#b4)" opacity=".8"')
    o += path(d, f'fill="url(#blue{"On" if on else "Off"})"')
    o += f'<clipPath id="k-{name}">{path(d)}</clipPath><g clip-path="url(#k-{name})">' + path(d, f'fill="none" stroke="{"#5b80f5" if on else "#1c3f80"}" stroke-width="6" filter="url(#b1)" opacity=".75"') + "</g>"
    o += path(d, f'fill="none" stroke="{"#f4f8ff" if on else "#9fc0f2"}" stroke-width="1.3" opacity=".9"')
    return o + path(text(*words), f'fill="{"#24356f" if on else "#dbe6f8"}"')

def chevron(points, w): return path("M" + "L".join(f"{x} {y}" for x, y in points), f'fill="none" stroke-width="{w}" stroke-linejoin="round" stroke-linecap="round"')
UP, DOWN = [(320, 246), (342, 224), (364, 246)], [(321, 371), (343, 391), (365, 371)]
LOUDER, QUIETER = [(196, 223), (217, 217), (218, 244)], [(191, 399), (212, 409), (215, 386)]
FF = "M330 257.500L342.500 263.500L330 269.500ZM343.500 257.500L356 263.500L343.500 269.500Z"
REW = "M357 346.500L344.500 352.500L357 358.500ZM343.500 346.500L331 352.500L343.500 358.500Z"
VOL = [text("V", 163, 178, 275, 17, turn=20), text("O", 175, 191, 285, 17, turn=20), text("L", 192, 203, 293, 17, turn=20)]
SELECT = text("SEL", 279, 317, 464, 16, turn=-33)

def frame_logo():
    plate = "M69 78.500H96Q108 79 111 87.500H260L262 79H278L277.500 87.500H290Q304 90 304 104Q303 119 290 120.500H69Z"
    d = text("Panasonic", 73, 298, 114.5, 32.5, "b")
    return path(plate, 'fill="#f4f3f1" stroke="#f4f3f1" stroke-width="2.500" opacity=".8" transform="translate(.8 1.2)"') + path(plate, 'fill="#2b2a2a" stroke="#1b1a1a" stroke-width="1"') + path(d, 'fill="#0b0b0b" stroke="#0b0b0b" stroke-width="2" transform="translate(.8 1.4)"') + path(d, 'fill="url(#silverType)" stroke="#f7f6f4" stroke-width=".9"')

def disc_logo():
    ink = "#27386b"
    strokes = "M104.500 458V489H94Q91 489 91 486V471Q91 468 94 468H104M116.500 468V489M144 468H131.500Q128.500 468 128.500 471V475.500Q128.500 478.500 131.500 478.500H140Q143 478.500 143 481.500V486Q143 489 140 489H127M168.500 474V471Q168.500 468 165.500 468H157Q154 468 154 471V486Q154 489 157 489H165.500Q168.500 489 168.500 486V483"
    s = f'<g fill="none" stroke-linecap="square" stroke-linejoin="round">' + path(strokes, f'stroke="{ink}" stroke-width="8.600"') + path(strokes, 'stroke="#a5a3a2" stroke-width="5.600"') + "</g>"
    return s + path(text("COMPACT", 111, 170, 461.4, 6.6, "b"), f'fill="{ink}"') + path(text("DIGITAL AUDIO", 88, 173, 503.6, 7, "b"), f'fill="{ink}"')

def print_on_glass():
    white, navy = "#d6d8de", "#4a62cf"
    o = ""
    for s, x0, x1, y, cap in (("DISP/CT", 590, 669, 426, 15.5), ("DISC", 757, 806, 426, 15.5), ("RANDOM", 1029, 1115, 426, 15.5), ("SCAN", 1160, 1219, 426, 15.5), ("REPEAT", 1273, 1354, 426, 15.5),
                              ("EFFECT", 1408, 1484, 407, 15.5), ("CENTER·SPK", 1381, 1498, 427.5, 15.5), ("MONO/LOC", 1511, 1617, 427.5, 15.5)):
        o += path(text(s, x0, x1, y, cap, slant=.2), f'fill="{white}"')
    o += f'<g stroke="{white}">' + chevron([(702, 416), (709, 423), (716, 416)], 2.4) + chevron([(849, 423), (856, 416), (863, 423)], 2.4) + "</g>"
    o += path(text("super bright multi-color display with 8band spectrum analyzer", 712, 1341, 386, 15.5, slant=.2), 'fill="#dcdde2"')
    o += path(text("60Wx4", 713, 783, 147, 16.5, "b", .2) + text("CD PLAYER/RDS RECEIVER WITH CHANGER CONTROL", 791, 1353, 147, 16.5, slant=.2), f'fill="{navy}"')
    o += f'<circle cx="1386" cy="137" r="14.500" fill="{navy}"/><circle cx="1405" cy="137" r="14.500" fill="{navy}"/>'
    o += '<g fill="none" stroke="#141a33" stroke-width="1.500"><path d="M1395.500 137A9.500 9.500 0 1 0 1386 146.500Q1392 146 1395.500 137Q1399 128 1405 127.500A9.500 9.500 0 1 1 1395.500 137"/><circle cx="1386" cy="137" r="5"/><circle cx="1405" cy="137" r="5"/></g>'
    o += path(text("R·D·S", 1422, 1488, 146.5, 18, "b", .2), f'fill="{navy}"')
    o += f'<rect x="1496" y="130" width="96" height="16.500" fill="{navy}"/>' + path(text("EON·PTY·CT", 1500, 1588, 144, 11.5), 'fill="#10152b"')
    o += path(text("REG", 1708, 1748, 303.5, 14.5), f'fill="{white}"')
    o += path(text("REMOTE", 470, 548, 419, 10, "b", 0, .8, -9), 'fill="#2a3047"')
    return o

def print_on_keys():
    w = "#f2f3f5"; o = '<circle cx="603" cy="456.500" r="5.200" fill="#f2f3f5"/>'
    for s, x0, x1, y, cap in (("2", 833, 849, 474, 20), ("3", 924, 940, 475, 20), ("R", 1023, 1037, 477, 17.5), ("4", 1067, 1084, 477, 20),
                              ("5", 1161, 1177, 479, 20), ("SCAN", 1186, 1246, 479, 17), ("REP", 1259, 1299, 479, 17), ("6", 1307, 1323, 479, 20), ("3·D", 1408, 1449, 480, 18), ("PTY", 1532, 1582, 479, 18)):
        o += path(text(s, x0, x1, y, cap, "b", .2), f'fill="{w}"')
    o += path("M697.500 453H701.500L697.300 473H692.300L695 459.800Q692.300 462 688.600 463L689.400 459Q694.500 457 697.500 453Z", f'fill="{w}"')  # a 1 without a foot
    return o + path("M1040.500 460L1062 468.500L1038 477Z", f'fill="{w}"')

def face():
    """Everything with the power off, without the outer frame."""
    ring = '<circle cx="348" cy="305" r="{}" {}/>'
    o = ['<rect x="50" y="38" width="1744" height="490" fill="#060607"/>',
         path("M62 96Q63 50 104 49H1748Q1780 51 1781 92Z", 'fill="url(#lip)"'), path("M66 66Q72 53 104 51.500H1750", 'fill="none" stroke="#b9b8b7" stroke-width="1.200" opacity=".55"'),
         # the clear strip at the left, seen past the metal
         path("M58 150H84Q92 300 66 452H58Z", 'fill="#16244f"'),
         path(FACE, 'fill="#000" opacity=".6" filter="url(#b2)" transform="translate(-1 2)"'),
         f'<clipPath id="face">{path(FACE)}</clipPath><g clip-path="url(#face)">', path(FACE, 'fill="url(#metal)"'), path(FACE, 'fill="url(#sheen)"'),
         path("M59 68H1780V71H59Z", 'fill="#fff" opacity=".9"'),
         # the ridge that sweeps around the controls
         path("M474 74Q300 106 226 166Q112 242 112 320Q115 400 208 456", 'fill="none" stroke="#000" stroke-width="16" opacity=".28" filter="url(#b9)"'),
         path("M470 68Q296 102 222 162Q108 238 108 320Q111 400 204 456Q300 500 400 519", 'fill="none" stroke="#4e4d4c" stroke-width="2"'),
         path("M476 68Q298 104 225 164Q111 240 111 320", 'fill="none" stroke="#fff" stroke-width="1.600" opacity=".8"'),
         path("M203 455Q290 490 400 505Q440 510 480 512Q440 517 400 514Q300 500 203 457Z", 'fill="#fbfaf8" opacity=".95" filter="url(#b1)"'),
         # the bright rail under the glass
         path("M486 456Q700 480 900 492Q1200 498 1480 494Q1680 489 1772 480V500Q1500 514 1100 512Q760 508 482 480Z", 'fill="url(#rail)"'),
         path("M484 482Q760 510 1100 514Q1500 516 1772 502V519H484Z", 'fill="url(#foot)"'), path("M484 482Q760 510 1100 514Q1500 516 1772 502", 'fill="none" stroke="#6b6968" stroke-width="1.200" opacity=".7"'), "</g>",
         path(FACE, 'fill="none" stroke="#2c2b2b" stroke-width="1.200" opacity=".7"')]
    o += [frame_logo(), path(text("DFX888", 85, 175, 154.5, 15.5, slant=.2), 'fill="#3a4a8e"'), disc_logo(), path(text("AUTO·P", 468, 545, 112.5, 14.5, turn=-6), 'fill="#5a5958"'), path(text("PWR", 489, 542, 504.5, 15.5, turn=3), 'fill="#2f4390"')]
    # glass
    o += [path(GLASS, 'fill="none" stroke="#fff" stroke-width="5" opacity=".75"'), path(GLASS, 'fill="#05060c" stroke="#05060c" stroke-width="3"'), path(GLASS, 'fill="url(#glassTone)"'), path(GLASS, 'fill="url(#glassShine)"'),
          path("M457 146Q700 116 1100 113Q1500 112 1746 124", 'fill="none" stroke="#1d2a63" stroke-width="5"'), path("M470 152Q720 122 1100 119Q1500 118 1640 124", 'fill="none" stroke="#aab4dc" stroke-width="1" opacity=".5"'),
          path(RIM + "Q380 430 372 425Q330 330 352 172Q380 162 409 163Z", 'fill="#ffffff" opacity=".035"'), path("M409 163Q500 166 580 193", 'fill="none" stroke="#fff" stroke-width="2.200" opacity=".85"'), path(RIM, 'fill="none" stroke="#c9d0ea" stroke-width="1.200" opacity=".4"'), print_on_glass()]
    # controls at the left
    o += [path(CRESCENT, 'fill="#0a0f22" stroke="#0a0f22" stroke-width="3" stroke-linejoin="round"'), path(CRESCENT, 'fill="url(#crescentOff)"'),
          path(ARM, 'fill="#26252a" stroke="#26252a" stroke-width="4" stroke-linejoin="round"'), path(ARM, 'fill="url(#arm)"'),
          path("M226 437L277 415Q300 425 316 416L255 459Q240 452 226 437Z", 'fill="#8c8a88" stroke="#1b1a1a" stroke-width="2"'),
          path(ROCKER, 'fill="#1c1b1b" stroke="#1c1b1b" stroke-width="4" stroke-linejoin="round"'), path(ROCKER, 'fill="url(#rocker)"'), path(ROCKER, 'fill="none" stroke="url(#rockerEdge)" stroke-width="1.500"'),
          '<g stroke-linecap="round" fill="none"><path d="M225 183L250 201M212 421L246 409" stroke="#5b5957" stroke-width="7"/><path d="M225.500 184.500L250.500 202.500M212.500 422.500L246.500 410.500" stroke="#dddbd8" stroke-width="3.500"/></g>',
          ring.format(121, 'fill="#000" opacity=".5" filter="url(#b4)" transform="translate(3 5)"'), ring.format(119, 'fill="url(#collar)" stroke="#2a2929" stroke-width="1.500"'), ring.format(117.5, 'fill="none" stroke="#fff" stroke-width="1.200" opacity=".6"'),
          ring.format(109, 'fill="#0b0f20"'), ring.format(105, 'fill="none" stroke="#1f2d66" stroke-width="7"'), ring.format(99, 'fill="#1a1919"'), ring.format(97, 'fill="url(#knob)"'), ring.format(96, 'fill="none" stroke="#fff" stroke-width="1.300" opacity=".75"'),
          path(LENS, 'fill="url(#lens)" stroke="#5d5b59" stroke-width="1.300"'), path("M264 332Q300 366 348 367Q396 366 432 332", 'fill="none" stroke="#fff" stroke-width="1.400" opacity=".8"'),
          '<g stroke="#4a4846">' + chevron(UP, 6) + chevron(DOWN, 6) + '</g><g stroke="#e9e7e4">' + chevron(UP, 2.8) + chevron(DOWN, 2.8) + "</g>",
          path(SEL, 'fill="#141313" stroke="#141313" stroke-width="5" stroke-linejoin="round"'), path(SEL, 'fill="url(#selKey)"'), path(SEL, 'fill="none" stroke="#dcdad7" stroke-width="1.200" opacity=".75"'),
          legends("#e2e0dd", "#56749f")]
    o += [blue_key(k, False) for k in KEYS] + [black_key(k) for k in BLACK] + [print_on_keys()]
    o += [path(OPEN, 'fill="#04050a" stroke="#04050a" stroke-width="4"'), path(OPEN, 'fill="url(#jet)" stroke="#50535c" stroke-width="1"'), path("M1660 124H1746Q1753 125 1754 132V150Q1754 157 1746 157H1671Q1666 157 1665 151Z", 'fill="#101114" stroke="#3a3c42" stroke-width="1"'),
          path("M1662 124H1745", 'stroke="#c9ccd6" stroke-width="1.400" opacity=".7"'), path(text("OPEN", 1677, 1745, 150, 16, "b", 0, .6), 'fill="#17181b" stroke="#9a9da6" stroke-width="1.100"')]
    return "".join(o)

def lens():
    """The edge of the lens over the display's left end."""
    return path(RIM, 'fill="none" stroke="#c9d0ea" stroke-width="1.300" opacity=".33"') + path("M409 163Q500 166 580 193", 'fill="none" stroke="#fff" stroke-width="2.200" opacity=".85"')

def legends(light, arrows):
    return f'<g fill="{light}">' + "".join(map(path, VOL)) + path(SELECT) + path(text("TUNE", 308, 384, 303, 19.5, "b")) + path(text("TRACK", 299, 392, 330, 19.5, "b")) + f'</g><g stroke="{light}">' + chevron(LOUDER, 2.6) + chevron(QUIETER, 2.6) + f'</g><g fill="{arrows}">' + path(FF) + path(REW) + "</g>"

def key_shapes():
    """The outlines of the keys, to light the pressed one; the volume key, the knob and SEL are apart."""
    return "".join(path(d) for d in [OPEN, *(d for d, _ in KEYS.values()), *(slab(*k) for k in BLACK.values())])

def knob_shapes():
    knob = f'<mask id="round"><circle cx="348" cy="305" r="97" fill="#fff"/>{path(LENS, 'stroke="#000" stroke-width="1.300"')}</mask><rect x="240" y="200" width="216" height="210" mask="url(#round)"/>'
    return knob + path(SEL)

def lights():
    """What the power adds, to be laid over `face`."""
    ring = lambda r, extra: f'<circle cx="348" cy="305" r="{r}" fill="none" {extra}/>'
    strips = "".join(path(f"M59 {a}H{x}Q{x + 2} {(a + b) / 2} {y} {b}H59Z", 'fill="#1794ff"') for a, b, x, y in ((166, 226, 70, 75), (230, 288, 76, 78), (292, 352, 78, 77), (356, 440, 76, 66)))
    o = [f'<g filter="url(#b2)" opacity=".7">{strips}</g>{strips}',
         f'<clipPath id="metalOnly">{path(FACE)}</clipPath><g clip-path="url(#metalOnly)">' + path(CRESCENT, 'fill="#1e8cff" filter="url(#b9)" opacity=".6"') + path("M484 482Q760 508 1100 512Q1500 514 1772 500V519H484Z", 'fill="url(#under)" mask="url(#fadeIn)"') + "</g>",
         path(CRESCENT, 'fill="#1f9bff" filter="url(#b2)"'), path(CRESCENT, 'fill="url(#crescentOn)"'), path("M226 166Q121 240 121 318Q123 392 203 443", 'fill="none" stroke="#a6e2ff" stroke-width="3" filter="url(#b1)" opacity=".8"'),
         path(ARM, 'fill="#5a4bff" filter="url(#b2)" opacity=".45"'), path("M243 153Q275 132 311 119", 'fill="none" stroke="#4a3cff" stroke-width="7" filter="url(#b2)"'), path("M285 190Q306 173 330 165", 'fill="none" stroke="#4a3cff" stroke-width="7" filter="url(#b2)"'),
         ring(107, 'stroke="#4a3bff" stroke-width="22" filter="url(#b4)" opacity=".6"'), ring(105, 'stroke="#4f46ff" stroke-width="9"'), ring(105, 'stroke="#aab4ff" stroke-width="3" filter="url(#b1)"'),
         path("M457 144Q700 114 1100 111Q1500 110 1580 113", 'fill="none" stroke="url(#fadeRight)" stroke-width="12" filter="url(#b4)" opacity=".75"'), path("M457 144.500Q700 114.500 1100 111.500Q1500 110.500 1580 113", 'fill="none" stroke="url(#fadeRight)" stroke-width="4"'),
         f'<g filter="url(#b2)" opacity=".7">{legends("#cfe0ff", "#cfe0ff")}</g>', legends("#ffffff", "#ffffff")]
    return "".join(o + [blue_key(k, True) for k in KEYS])

def svg(body): return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}"><defs>{DEFS}</defs>{body}</svg>'
