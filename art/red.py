#!/usr/bin/env python3
"""Draws the red faceplate as SVG. Units are pixels of a 1400x431 design grid."""
import math, re, sys
import xml.etree.ElementTree as ET
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen

HERE = Path(__file__).parent
W, H = 1400, 431
FONTS = {k: TTFont(HERE / "fonts" / f) for k, f in {
    "wide": "Michroma-Regular.ttf", "label": "BarlowCondensed-Medium.ttf", "dash": "OpenSans-Regular.ttf"}.items()}

def text(s, x, y, size, fill, font="label", anchor="start", slant=0.0, stretch=1.0, bold=0.0, track=0.0):
    """Text as an outline, so rendering never depends on installed fonts."""
    f = FONTS[font]; gs, cmap = f.getGlyphSet(), f.getBestCmap(); k = size / f["head"].unitsPerEm
    adv = [gs[cmap[ord(c)]].width * k * stretch + track for c in s]
    x -= {"start": 0, "middle": .5, "end": 1}[anchor] * (sum(adv) - track)
    pen = SVGPathPen(gs, ntos=lambda v: f"{v:.2f}")
    for c, a in zip(s, adv):
        gs[cmap[ord(c)]].draw(TransformPen(pen, (k * stretch, 0, k * slant, -k, x, y))); x += a
    st = f' stroke="{fill}" stroke-width="{bold}" stroke-linejoin="round"' if bold else ""
    return f'<path d="{pen.getCommands()}" fill="{fill}"{st}/>'

def rpoly(pts, r=3):
    """Polygon path with rounded corners."""
    d, n = "", len(pts)
    for i, p in enumerate(pts):
        a, b = pts[i - 1], pts[(i + 1) % n]
        def toward(q):
            l = math.dist(p, q); t = min(r / l, .5); return p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t
        s, e = toward(a), toward(b)
        d += f'{"L" if d else "M"}{s[0]:.2f} {s[1]:.2f}Q{p[0]:.2f} {p[1]:.2f} {e[0]:.2f} {e[1]:.2f}'
    return d + "Z"

def grad(id, stops, x1=0, y1=0, x2=0, y2=1, user=False):
    u = ' gradientUnits="userSpaceOnUse"' if user else ""
    s = "".join(f'<stop offset="{o}" stop-color="{c}"' + (f' stop-opacity="{a[0]}"' if a else "") + "/>" for o, c, *a in stops)
    return f'<linearGradient id="{id}" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}"{u}>{s}</linearGradient>'

DEFS = "".join([
    grad("shellTop", [(0, "#343435"), (.25, "#474748"), (1, "#565657")]),
    grad("shell", [(0, "#1b1c20"), (.12, "#25262b"), (.33, "#54555a"), (.52, "#3c3d42"), (.72, "#38393e"), (1, "#1b1c20")]),
    grad("shellBot", [(0, "#0c0e12"), (1, "#010102")]),
    grad("shellFade", [(0, "#000", 0), (.5, "#000", .12), (1, "#000", .45)], 0, 0, 1, 0),
    grad("bevel", [(0, "#d9d9d9"), (.07, "#f2f2f2"), (.2, "#a2a2a2"), (.36, "#565959"), (.55, "#454848"), (.62, "#2a2c2c"), (1, "#191b1b")], 0, 0, 1, 0),
    grad("panelV", [(0, "#8c8c8c"), (.18, "#838383"), (.42, "#606060"), (.6, "#262626"), (.8, "#000"), (1, "#000")], 0, 69, 0, 385, True),
    grad("panelH", [(0, "#fff"), (.3, "#fff"), (.42, "#8a8a8a"), (.58, "#4a4a4a"), (.8, "#262626"), (1, "#1a1a1a")], 79, 0, 1316, 0, True),
    grad("silver", [(0, "#fbfbfb"), (.16, "#d8d8da"), (.3, "#a5a5aa"), (.5, "#74747b"), (.72, "#7c7c83"), (.9, "#8d8d94"), (1, "#6a6a70")], 0, 123, 0, 363, True),
    grad("edgeL", [(0, "#fff"), (.35, "#c9c9c9"), (.6, "#6e6e6e"), (1, "#8d8d8d")], 0, 69, 0, 378, True),
    grad("slotEdge", [(0, "#a8a8a8"), (.4, "#6d7070"), (.75, "#3a3c3c"), (1, "#2c2e2e")], 172, 0, 1137, 0, True),
    grad("red", [(0, "#f4877f"), (.12, "#ea5a50"), (.5, "#dd3f35"), (.53, "#c9231a"), (.8, "#e2352b"), (1, "#f4564b")]),
    grad("redPressed", [(0, "#ffb0a6"), (.5, "#ff7061"), (.53, "#ff4c3b"), (1, "#ff8a7a")]),
    grad("redbar", [(0, "#8f1712"), (.12, "#d9231a"), (.6, "#ee2a18"), (1, "#a01a14")], 0, 0, 1, 0),
    grad("glass", [(0, "#8b8d8d"), (.12, "#5d5f5f"), (.55, "#1d1e1e"), (.58, "#000"), (1, "#060606")]),
    grad("key", [(0, "#3c3e3e"), (.35, "#1c1d1d"), (.6, "#000"), (1, "#141515")]),
    grad("cap", [(0, "#fff"), (.4, "#c4c4c4"), (1, "#565858")]),
    grad("rail", [(0, "#a9a9b2"), (.75, "#8b8b94"), (.8, "#e8e8ec"), (1, "#d8d8dc")]),
    grad("door", [(0, "#4a4c4c"), (.4, "#2b2d2d"), (1, "#050606")]),
    grad("chrome", [(0, "#2d2d2d"), (.3, "#fafafa"), (.55, "#5a5a5a"), (1, "#1c1c1c")]),
    grad("rim", [(0, "#f6f6f6"), (.45, "#bdbdbd"), (.62, "#1a1a1a"), (1, "#050505")], .1, 0, .9, 1),
    '<radialGradient id="ringGlow"><stop offset=".84" stop-color="#ff3a24"/><stop offset=".93" stop-color="#e3261a"/><stop offset="1" stop-color="#9c1a13"/></radialGradient>',
    '<radialGradient id="well"><stop offset=".8" stop-color="#000"/><stop offset=".93" stop-color="#1a0203"/><stop offset="1" stop-color="#5e0c0a"/></radialGradient>',
    f'<mask id="fade" maskUnits="userSpaceOnUse" x="0" y="0" width="{W}" height="{H}"><rect width="{W}" height="{H}" fill="url(#panelH)"/></mask>',
    '<filter id="soft" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="5"/></filter>',
    '<filter id="soft2" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="1.2"/></filter>',
])

def shell():
    o = [f'<clipPath id="body"><rect x="1" y="0.5" width="1398" height="430" rx="27"/></clipPath><g clip-path="url(#body)">',
         '<rect width="1400" height="431" fill="url(#shell)"/><rect width="1400" height="431" fill="url(#shellFade)"/>',
         '<rect width="1400" height="29" fill="url(#shellTop)"/><rect y="28.5" width="1400" height="1" fill="#0c0c0e"/>',
         '<rect y="403" width="1400" height="28" fill="url(#shellBot)"/><rect y="402" width="1400" height="1.2" fill="#33353a"/>',
         '<rect x="1.8" y="1.2" width="1396.4" height="428.6" rx="26" fill="none" stroke="#9a9a9c" stroke-opacity=".55" stroke-width="1.3"/></g>']
    frame = 'M84 33H1316Q1335 34 1338 58Q1352 216 1338 374Q1335 397 1314 398H86Q66 397 63 374Q46 216 63 58Q66 34 84 33Z'
    o += [f'<path d="{frame}" fill="#000" stroke="#000" stroke-width="7" stroke-opacity=".35" filter="url(#soft2)"/>', f'<path d="{frame}" fill="#020202"/>',
          '<path d="M80 45H1310L1318 53H104L98 62Z" fill="#3d3f3f" opacity=".85"/>',
          '<path d="M101 69L104 58Q106 53 113 52.5H1308Q1318 53 1318 64V69Z" fill="url(#bevel)"/>',
          '<path d="M762 69Q786 54 808 53H1308Q1317 54 1317 69Z" fill="#050606" opacity=".72"/><path d="M104 69H1318" stroke="#5b5d5d" stroke-width=".8" opacity=".7"/>']
    return "".join(o)

PANEL = "M101 69H1316V376Q1316 380 1311 380H112Q105 380 103 373L80 240Z"

def panel():
    slot = "M172 69L184 97Q188 106 199 107Q660 141 1108 109Q1121 108 1126 98L1137 74V69Z"
    o = [f'<path d="{PANEL}" fill="#000"/><g mask="url(#fade)"><path d="{PANEL}" fill="url(#panelV)"/></g>',
         '<path d="M101 69L80 240L103 373Q105 380 112 380" fill="none" stroke="#000" stroke-width="7"/>',
         '<path d="M99 69L78 240L101 374Q103 382 112 382" fill="none" stroke="url(#edgeL)" stroke-width="1.8"/>',
         f'<path d="{slot}" fill="#010101"/><path d="M172 70L184 98Q188 107.5 199 108.5Q660 142.5 1108 110.5Q1122 109 1127 99L1138 74H1315" fill="none" stroke="url(#slotEdge)" stroke-width="1.5"/>',
         '<path d="M190 101Q660 134 1118 103" fill="none" stroke="#2a2c2c" stroke-width="1.2" opacity=".8"/>',
         # lower trim
         '<path d="M112 370H401L432 344H497L508 331" fill="none" stroke="#8f9191" stroke-width="1.1"/><path d="M116 379H1262L1284 344H1313" fill="none" stroke="#6b6d6d" stroke-width="1"/>',
         '<path d="M1270 379L1290 348H1317V372Q1316 379 1309 379Z" fill="#050606" stroke="#77797a" stroke-width=".9"/>']
    return "".join(o)

BOX = {}  # key id -> bounding box, filled in while drawing

def note(id, pts, m=5):
    xs, ys = [q[0] for q in pts], [q[1] for q in pts]
    BOX[id] = (min(xs) - m, min(ys) - m, max(xs) - min(xs) + 2 * m, max(ys) - min(ys) + 2 * m)

def poly_btn(pts, kind, glyph, id, r=4):
    note(id, pts)
    p = rpoly(pts, r); cx = sum(q[0] for q in pts) / len(pts); cy = sum(q[1] for q in pts) / len(pts)
    inner = rpoly([(cx + (x - cx) * (1 - 3 / abs(x - cx)) if abs(x - cx) > 3 else x, cy + (y - cy) * (1 - 3 / abs(y - cy)) if abs(y - cy) > 3 else y) for x, y in pts], r)
    o = f'<g id="{id}"><path d="{p}" fill="#000" stroke="#050505" stroke-width="3.4"/>'
    if kind == "red":
        xs = [q[0] for q in pts]; ys = [q[1] for q in pts]
        rib = "".join(f'M{x:.1f} {min(ys)}V{max(ys)}' for x in [min(xs) + 2.6 * i for i in range(int((max(xs) - min(xs)) / 2.6) + 1)])
        o += f'<clipPath id="c-{id}"><path d="{p}"/></clipPath><path d="{p}" fill="url(#red)"/><path clip-path="url(#c-{id})" d="{rib}" stroke="#7a0f0a" stroke-width=".8" opacity=".33"/>'
        o += f'<path d="{inner}" fill="none" stroke="#ffb7ad" stroke-width="1.1" opacity=".75"/>'
    else:
        o += f'<path d="{p}" fill="url(#glass)"/><path d="{p}" fill="none" stroke="#9fa1a1" stroke-width="1.1" opacity=".8"/><path d="{inner}" fill="none" stroke="#000" stroke-width="1" opacity=".5"/>'
    return o + glyph + "</g>"

HANDSET = "M-19 5C-20-1-17-6-10-7Q2-9 13-1Q20 4 18 10L15 14Q13 16 10 14L6 11Q4 9 5 6L6 4Q-1 0-8 1L-9 5Q-9 8-12 8L-16 8Q-19 8-19 5Z"

def left():
    note("eject", [(105, 71.5), (159, 95)])
    silver = ("M444 243A120 120 0 1 1 204 243A120 120 0 1 1 444 243Z", rpoly([(113, 179), (198, 178), (262, 139), (262, 200), (214, 187.5), (114, 187.5)], 1.5),
              rpoly([(111, 299), (217, 299), (262, 280), (272, 351), (238, 334), (197, 307.5), (113, 307.5)], 1.5), rpoly([(125, 220), (214, 213), (214, 274), (126, 267), (111, 243)], 5))
    o = ['<circle cx="326" cy="248" r="122" fill="#000" opacity=".55" filter="url(#soft)"/>']
    o += [f'<path d="{d}" fill="#111" stroke="#1b1b1b" stroke-width="2.6"/>' for d in silver]
    o += [f'<path d="{d}" fill="url(#silver)"/>' for d in silver]
    o += ['<circle cx="324" cy="243" r="119" fill="none" stroke="#fff" stroke-opacity=".28" stroke-width="1.2"/>']
    # illuminated ring
    ticks = "".join(f'M{324+92*math.cos(a):.2f} {243+92*math.sin(a):.2f}L{324+100.5*math.cos(a):.2f} {243+100.5*math.sin(a):.2f}' for a in [math.radians(i * 2) for i in range(180)])
    o += ['<circle cx="324" cy="243" r="108" fill="#57494a"/>',
          '<g id="ring"><circle cx="324" cy="243" r="105" fill="#8a5b58"/><circle cx="324" cy="243" r="101.5" fill="url(#ringGlow)"/>', f'<path d="{ticks}" stroke="#6d0f0b" stroke-width="1" opacity=".75"/></g>',
          '<circle id="well" cx="324" cy="243" r="92" fill="url(#well)"/>', knob(),
          poly_btn([(128, 128), (224, 128), (239, 149.5), (197, 177), (113.5, 176)], "red", text("SRC", 168.5, 158, 17, "#0b0000", "wide", "middle", stretch=1.0, bold=1.7), "src"),
          poly_btn([(130, 226.5), (206, 221), (206, 264.5), (129, 259.5), (119, 243)], "red", f'<path d="{HANDSET}" transform="translate(165 241) rotate(6) scale(1 .78)" fill="#0b0000"/>', "phone"),
          poly_btn([(114, 309), (195, 309), (238, 335), (225, 357), (130, 357)], "red",
                   text("BAND", 160, 339, 13.4, "#0b0000", "wide", "middle", bold=1.4) + '<path d="M201 332L212 330L210 346L200 346.500" fill="none" stroke="#0b0000" stroke-width="1.7"/><path d="M192 341L200 334L200 338Q205 338 206 342L200 342L200 346Z" fill="#0b0000"/>', "band"),
          # eject
          f'<g id="eject"><path d="{rpoly([(107,71.5),(150,71.5),(159,95),(105,95)],2.5)}" fill="url(#key)" stroke="#e0342a" stroke-width="1.8"/><path d="M128.500 75L137 84.500H120ZM121 86.500H136V89.500H121Z" fill="#e2362b"/></g>',
          text("OFF", 246, 139.5, 14, "#d2d2d2", anchor="middle", track=.4), '<path d="M243 122.500H250" stroke="#cfcfcf" stroke-width="1"/><circle cx="243" cy="122.500" r="1.500" fill="#cfcfcf"/><circle cx="250" cy="122.500" r="1.500" fill="#cfcfcf"/>']
    return "".join(o)

def knob():
    cx, cy, r = 321, 240, 83
    keys = [(0, 128), (8, 84), (24, 112), (38, 50), (62, 30), (84, 15), (99, 13), (109, 44), (119, 108), (130, 74), (148, 38), (166, 58), (180, 104), (195, 122), (206, 46), (226, 22), (246, 36), (268, 58), (281, 14), (291, 24), (306, 122), (320, 96), (340, 58), (360, 128)]
    def shade(a):
        for (a0, v0), (a1, v1) in zip(keys, keys[1:]):
            if a0 <= a <= a1: t = (a - a0) / (a1 - a0); t = t * t * (3 - 2 * t); return round(v0 + (v1 - v0) * t)
    o = [f'<circle cx="{cx+3}" cy="{cy+5}" r="{r+2}" fill="#000" opacity=".8" filter="url(#soft2)"/><circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#rim)"/><circle cx="{cx+1}" cy="{cy+1}" r="78.5" fill="#1b1b1b"/>']
    rim, o = o, []
    R = 78
    for i in range(0, 360, 2):
        a, b = math.radians(i - 90 - .4), math.radians(i + 2 - 90 + .4); v = shade(i + 1)
        o.append(f'<path d="M{cx+1} {cy+1}L{cx+1+R*math.cos(a):.2f} {cy+1+R*math.sin(a):.2f}A{R} {R} 0 0 1 {cx+1+R*math.cos(b):.2f} {cy+1+R*math.sin(b):.2f}Z" fill="rgb({v},{v+1},{v+1})"/>')
    o += [f'<circle cx="{cx+1}" cy="{cy+1}" r="{q/10}" fill="none" stroke="#000" stroke-width=".7" opacity=".2"/>' for q in range(30, 780, 17)]
    return f'<g id="rim">{"".join(rim)}</g><g id="disc">{"".join(o)}</g>'

def right():
    red = "#dc3228"
    o = [f'<path d="M447 200H515L517 205.500L447 204.500Z" fill="url(#redbar)"/><path d="M447 281L517 280V284.500L447 285.500Z" fill="url(#redbar)"/>',
         poly_btn([(423, 143), (496, 143), (517, 191.5), (447, 191.5), (418, 150)], "glass", f'<g fill="none" stroke="{red}" stroke-width="3.6"><circle cx="466" cy="163" r="9"/><path d="M472 170L484 181" stroke-width="4.600"/></g>', "search"),
         poly_btn([(456, 226), (512, 228), (523, 243), (513, 257), (452, 260)], "glass", f'<rect x="469" y="240.500" width="33.500" height="5" rx="1" fill="{red}"/>', "disp"),
         poly_btn([(449, 294), (516, 293), (499, 342), (431, 343), (419, 336)], "glass", f'<path d="M464 313H478Q485 313 485 319.500Q485 326 478 326H457" fill="none" stroke="{red}" stroke-width="3.500"/><path d="M455 313L467 308V318Z" fill="{red}"/>', "back"),
         text("DIMMER", 521, 298, 14.5, "#7d7f80", track=.2), '<path d="M523 281.500H529" stroke="#7d7f80"/><circle cx="523" cy="281.500" r="1.500" fill="#7d7f80"/><circle cx="529" cy="281.500" r="1.500" fill="#7d7f80"/>']
    return "".join(o)

REPEAT = '<path d="M-11 2V-3H6M11-2V3H-6" fill="none" stroke="{c}" stroke-width="2.200"/><path d="M5-7L12-3L5-1ZM-5 7L-12 3L-5 1Z" fill="{c}"/>'
SHUFFLE = '<path d="M-11-5L-7-5L4 5L8 5M-11 5L-7 5L4-5L8-5M-3-5L1-5L5 0L1 5L-3 5L-7 0Z" fill="none" stroke="{c}" stroke-width="1.700"/><path d="M7-8L12-5L7-2ZM7 8L12 5L7 2Z" fill="{c}"/>'

def bottom():
    g = "#77797a"
    o = [f'<path d="M{a+3} 316H{b}L{b-3} 321.500H{a}Z" fill="url(#redbar)"/>' for a, b in [(533, 706), (739, 938), (972, 1171)]]
    o += ['<rect x="506" y="321" width="807" height="8" fill="url(#rail)"/><path d="M588 343H611M693 343H714M771 343H791M849 343H868M926 343H946M1004 343H1023M1081 343H1100M1159 343H1284" stroke="#55585a" stroke-width="1"/>',
          text("TRACK", 616.5, 311.5, 14.5, g, anchor="middle", track=.4), text("S.Rtrv", 912.5, 311.5, 14.5, g, anchor="middle", track=.6),
          f'<path d="M748 311.500L756 303L764 311.500M828 303L836 311.500L844 303" fill="none" stroke="{g}" stroke-width="1.800"/>',
          f'<path d="M977 302.500L985 307L977 311.500ZM994 302.500H997.500V311.500H994ZM999.500 302.500H1003V311.500H999.500Z" fill="{g}"/><path d="M987 312L992 302" stroke="{g}"/>',
          f'<g transform="translate(1067.500 306.500)">{SHUFFLE.format(c=g)}</g><g transform="translate(1143.500 306.500)">{REPEAT.format(c=g)}</g>']
    red = "#dc2a20"
    prev = f'<path d="M534.500 344.500H537L533.500 357H531ZM551 344.500L547.500 357L536 350.700ZM567 344.500L562 357L550 350.700Z" fill="{red}"/>'
    nxt = f'<path d="M641 344.500L656 350.700L637.500 357ZM656 344.500L667 350.700L652.500 357ZM667.500 344.500H670L666.500 357H664Z" fill="{red}"/>'
    keys = [("prev", 528, 592, 577, 508, prev), ("next", 629, 694, 678, 611, nxt)]
    for i, (a, b, c, d) in enumerate([(732, 771, 756, 713), (809, 848, 834, 790), (886, 926, 911, 868), (965, 1003, 989, 946), (1042, 1081, 1067, 1023), (1120, 1159, 1144, 1100)], 1):
        keys.append((f"n{i}", a, b, c, d, text(str(i), (a + b + c + d) / 4 + .5, 357, 15.5, red, "wide", "middle", slant=.22, bold=.9)))
    for id, a, b, c, d, gl in keys:
        p = rpoly([(a, 333), (b, 333), (c, 368), (d, 368)], 4); note(id, [(d, 333), (b, 368)], 4)
        o.append(f'<g id="{id}"><path d="{p}" fill="url(#key)" stroke="#a9abab" stroke-width="1"/><path d="{rpoly([(a+.5,333),(b-.5,333),(b-4,340),(a-3.5,340)],1.5)}" fill="url(#cap)"/>{gl}</g>')
    return "".join(o)

def door():
    return "".join(['<path d="M1316 74V136H1219V273H1317V340" fill="none" stroke="#4c4e4f" stroke-width="1.100"/><rect x="1219" y="136" width="97" height="137" fill="#030303"/>',
        '<rect x="1227" y="136" width="67.500" height="136" fill="url(#door)"/><path d="M1227 200L1294.500 187V272H1227Z" fill="#000" opacity=".55"/><rect x="1221" y="138" width="5" height="133" fill="url(#chrome)"/><path d="M1310 137V270" stroke="#3a3c3c"/>',
        '<path d="M1291 153H1234V189M1234 219V255H1291" fill="none" stroke="#fff" stroke-width="4"/><path d="M1232 195L1243 204L1232 213Z" fill="#fff"/>',
        text("DEH-09BT", 1259, 294, 15.5, "#77797a", anchor="middle", track=1),
        '<circle cx="1226" cy="325" r="26.500" fill="#2b2d2d"/><circle cx="1226" cy="325" r="25" fill="#0a0a0a"/><circle cx="1226" cy="325" r="17" fill="#000" stroke="#3b3d3d" stroke-width="2"/><circle cx="1226" cy="325" r="11.500" fill="#000" stroke="#1c1e1e" stroke-width="2"/>'])

# --- LCD: slanted 14-segment characters whose segments are rows of small blocks
CW, CH, T, PITCH, LX, LY, SK = 32.0, 62.5, 4.9, 41.6, 614.0, 207.5, .145
SEG = {" ": "", "-": "gn", "/": "kl", "+": "gnip", "*": "ghiknlpm", ".": "p", ",": "l", "'": "k", "(": "km", ")": "hl", "!": "bc", "?": "abnp", "&": "ahkglmd", ":": "ip", "_": "d", "=": "gnd",
       "0": "abcdefkl", "1": "kbc", "2": "abngde", "3": "abncd", "4": "fgnbc", "5": "afgncd", "6": "afgnecd", "7": "abc", "8": "abcdefgn", "9": "abfgncd",
       "A": "efabcgn", "B": "abcdipn", "C": "afed", "D": "abcdip", "E": "afgned", "F": "afge", "G": "afedcn", "H": "febcgn", "I": "adip", "J": "bcde", "K": "fegkm", "L": "fed", "M": "fehkbc", "N": "fehmbc", "O": "abcdef",
       "P": "abfegn", "Q": "abcdefm", "R": "abfegnm", "S": "afgncd", "T": "aip", "U": "fedcb", "V": "felk", "W": "felmcb", "X": "hklm", "Y": "hkp", "Z": "akld", "i": "ip", "o": "cdegn", "d": "bcdegn"}

def segment(n):
    t, w, h, m = T, CW, CH, CH / 2
    def hor(x0, x1, y, k, cut0=True, cut1=True):
        s = (x1 - x0) / k; out = []
        for i in range(k):
            a, b = x0 + i * s + .55, x0 + (i + 1) * s - .55
            out.append([(a + (t * .55 if i == 0 and cut0 and y > 1 and y < h - t - 1 else 0), y), (b, y), (b, y + t), (a + (0 if y > 1 else (t * .6 if i == 0 and cut0 else 0)), y + t)] )
        return out
    def ver(x, y0, y1, k=3):
        s = (y1 - y0) / k; return [[(x, y0 + i * s + .55), (x + t, y0 + i * s + .55), (x + t, y0 + (i + 1) * s - .55), (x, y0 + (i + 1) * s - .55)] for i in range(k)]
    def dia(x0, y0, x1, y1, k=3):
        out = []
        for i in range(k):
            a, b = (i + .06) / k, (i + .94) / k; xa, xb = x0 + (x1 - x0) * a, x0 + (x1 - x0) * b; ya, yb = y0 + (y1 - y0) * a, y0 + (y1 - y0) * b
            out.append([(xa, ya), (xa + t, ya), (xb + t, yb), (xb, yb)])
        return out
    c = w / 2 - t / 2; top, bot = t + .8, h - t - .8; g0, g1 = m - t / 2 - .8, m + t / 2 + .8
    return {"a": lambda: hor(1.5, w - 1.5, 0, 5), "d": lambda: hor(1.5, w - 1.5, h - t, 5), "g": lambda: hor(1.5, w / 2, m - t / 2, 3), "n": lambda: hor(w / 2, w - 1.5, m - t / 2, 3),
            "f": lambda: ver(0, 3, g0 + 1.5), "b": lambda: ver(w - t, 3, g0 + 1.5), "e": lambda: ver(0, g1 - 1.5, h - 3), "c": lambda: ver(w - t, g1 - 1.5, h - 3),
            "i": lambda: ver(c, top, g0), "p": lambda: ver(c, g1, bot), "h": lambda: dia(t + 1, top, c - 1, g0), "k": lambda: dia(w - 2 * t - 1, top, c + 1, g0),
            "l": lambda: dia(c - 1, g1, t + 1, bot), "m": lambda: dia(c + 1, g1, w - 2 * t - 1, bot)}[n]()

def blocks(polys, ox, oy, h=CH):
    return "".join("M" + "L".join(f"{ox + x + (h - y) * SK:.2f} {oy + y:.2f}" for x, y in p) + "Z" for p in polys)

LCD_GLASS = '<rect x="587.500" y="158.500" width="560" height="140" rx="4" fill="#000" fill-opacity=".45" stroke="#3a3c3c" stroke-opacity=".28"/>'

def lcd(msg, bar=28, icons=("srtrv", "repeat", "shuffle", "phone", "bt")):
    w = "#f7fbff"; on = off = ""
    for i in range(12):
        ch = msg[i] if i < len(msg) else " "
        for s in "abcdefgnhiklmp":
            d = blocks(segment(s), LX + i * PITCH, LY)
            if s in SEG[ch]: on += d
            else: off += d
    lv = lvoff = ""
    for row in range(3):
        for i in range(28):
            d = blocks([[(i * 6.62, 0), (i * 6.62 + 5.4, 0), (i * 6.62 + 5.4, 5.4), (i * 6.62, 5.4)]], 663.5 - .0 + (2 - row) * 1.0, 180 + row * 6.75, 5.4)
            if i < min(bar, 26 + row): lv += d
            else: lvoff += d
    o = [LCD_GLASS,
         f'<path d="{off}{lvoff}" fill="#cfe0ff" opacity=".028"/>', f'<path d="{on}{lv}" fill="{w}" opacity=".5" filter="url(#soft2)"/><path d="{on}{lv}" fill="{w}"/>']
    ic = {"srtrv": f'<path d="M992 181H1041L1039 194.500H990Z" fill="{w}"/>' + text("S.Rtrv", 1015.5, 191.6, 9.6, "#050505", "wide", "middle", slant=.15, bold=.4, stretch=.86),
          "repeat": f'<g transform="translate(1087 187.500)">{REPEAT.format(c=w)}</g>', "shuffle": f'<g transform="translate(1116 187.500)">{SHUFFLE.format(c=w)}</g>',
          "phone": f'<path d="M1126 207.500Q1113 210 1115 222L1120 223.500L1121.500 219L1119.500 217.500Q1120 214 1123 212.500L1125 214L1128 210Z" fill="{w}"/>',
          "bt": f'<rect x="1111.500" y="251" width="12.500" height="19" rx="6.200" fill="{w}"/><path d="M1114.500 256.500L1121 264.500L1117.700 267.500V253.500L1121 256.500L1114.500 264.500" fill="none" stroke="#050505" stroke-width="1.200"/>'}
    return "".join(o) + "".join(ic[i] for i in icons)

def brand(name):
    c = "#c9c9d2"
    if name == "Pioneer":  # traced lettering, not a font
        return f'<path d="{(HERE / "wordmark.path").read_text().strip()}" fill="{c}" fill-rule="evenodd"/>'
    return text(name[0], 627, 151.5, 27.5, c, "wide", slant=.3, bold=2, stretch=1.15) + text(name[1:].replace("i", "\u0131"), 656, 151.5, 17.6, c, "wide", slant=.3, bold=1.5, stretch=1.42, track=1.9)

def svg(body, box=(0, 0, W, H), defs=DEFS):
    x, y, w, h = box
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {w} {h}" width="{w}" height="{h}"><defs>{defs}</defs>{body}</svg>'

def face(name):
    return shell() + panel() + left() + right() + bottom() + door() + brand(name)

def preview(out, msg="BT/USB/iPod-", name="Pioneer"):
    Path(out).write_text(svg(face(name) + lcd(msg)))

def recolour(text, change):
    """Applies `change` to the reds only, so metal and glass stay as they are."""
    def one(m):
        c = [int(m[1][i:i + 2], 16) for i in (0, 2, 4)]
        if c[0] < 1.45 * max(c[1], c[2]) or c[0] < 60: return m[0]
        return "#" + "".join(f"{max(0, min(255, round(v))):02x}" for v in change(c))
    return re.sub(r"#([0-9a-f]{6})\b", one, text)

def unlit(c):
    grey = sum(c) / 3
    return [(v * .55 + grey * .45) * .42 for v in c]

def hot(c):
    return [v + (255 - v) * k for v, k in zip(c, (.6, .34, .28))]

def split(name="Pioneer"):
    """Writes the layers the app stacks: base, lights, one set per key, the knob."""
    ET.register_namespace("", "http://www.w3.org/2000/svg")
    ns = "{http://www.w3.org/2000/svg}"
    root = ET.fromstring(svg(face(name)))
    out = HERE.parent / "ui" / "red"; out.mkdir(parents=True, exist_ok=True)
    parents = {c: p for p in root.iter() for c in p}
    def take(e):
        parents[e].remove(e); return ET.tostring(e, encoding="unicode")
    by_id = {e.get("id"): e for e in root.iter() if e.get("id")}
    lights = take(by_id["ring"]) + "".join(take(e) for e in [e for e in root.iter(ns + "path") if e.get("fill") == "url(#redbar)"])
    def write(file, text): (out / f"{file}.svg").write_text(text)
    rim = take([e for e in root.iter(ns + "circle") if e.get("id") == "well"][0]) + take(by_id["rim"])
    write("rim", svg(rim, (224, 143, 200, 200)))
    write("disc", svg(take(by_id["disc"]), (322 - 79, 241 - 79, 158, 158)))
    write("lights", svg(lights)); write("lights-off", recolour(svg(lights), unlit))
    for id, box in BOX.items():
        one = svg(take(by_id[id]), box)
        write(id, one); write(f"{id}-off", recolour(one, unlit)); write(f"{id}-hot", recolour(one, hot))
    body = "".join(ET.tostring(e, encoding="unicode") for e in root if e.tag != ns + "defs")
    write("base", svg(body + LCD_GLASS))
    write_slint(); write_segments()

NAMES = dict(src="src", phone="phone", band="band", eject="eject", search="search", disp="disp", back="back", prev="prev", next="next", **{f"n{i}": f"n{i}" for i in range(1, 7)})

def write_slint():
    keys = "\n".join(f'''    Key {{
        id: "{NAMES[id]}"; u: root.u; light: root.light; gloom: root.gloom; down: root.down == "{NAMES[id]}";
        box-x: {x:g}; box-y: {y:g}; box-w: {w:g}; box-h: {h:g};
        off: @image-url("red/{id}-off.svg"); on: @image-url("red/{id}.svg"); hot: @image-url("red/{id}-hot.svg");
        pressed => {{ root.key-down("{NAMES[id]}"); }}
        released => {{ root.key-up("{NAMES[id]}"); }}
    }}''' for id, (x, y, w, h) in BOX.items())
    (HERE.parent / "ui" / "red_keys.slint").write_text(f'''// Generated by art/red.py; do not edit.
import {{ Key }} from "key.slint";

export component RedKeys inherits Rectangle {{
    in property <length> u;
    in property <float> light;
    in property <float> gloom;
    in property <string> down;
    callback key-down(string);
    callback key-up(string);
{keys}
}}
''')

def write_segments():
    """The LCD geometry for the app: every segment as closed outlines, slant included."""
    order = "abcdefgnhiklmp"
    bits = lambda s: sum(1 << order.index(c) for c in s)
    seg = ",\n".join(f'    "{blocks(segment(s), 0, 0)}"' for s in order)
    char = lambda c: "'\\''" if c == "'" else f"'{c}'"
    table = "".join(f"    ({char(c)}, {bits(s):#06x}),\n" for c, s in sorted(SEG.items()) if s)
    cell = blocks([[(0, 0), (5.4, 0), (5.4, 5.4), (0, 5.4)]], 0, 0, 5.4)
    (HERE.parent / "src" / "ui" / "segments.rs").write_text(f'''// Generated by art/red.py; do not edit.

/// Outlines of the 14 segments, relative to a character's top left corner.
pub const SEGMENTS: [&str; 14] = [
{seg},
];

/// Lit segments per character, as a bit set over `SEGMENTS`.
pub const CHARACTERS: &[(char, u16)] = &[
{table}];

pub const LEFT: f32 = {LX};
pub const TOP: f32 = {LY};
pub const PITCH: f32 = {PITCH};
/// One block of the level meter.
pub const METER_BLOCK: &str = "{cell}";
''')

if __name__ == "__main__":
    if sys.argv[1:2] == ["preview"]:
        preview(*sys.argv[2:])
    else:
        split(*sys.argv[1:])
