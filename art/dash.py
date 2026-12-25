#!/usr/bin/env python3
"""Draws the dashboard of a Volkswagen Caddy as SVG, traced over photos. Units: a 1400x1810 grid."""
import math, subprocess, sys, tempfile
from pathlib import Path
import red
from red import grad, rpoly, text

W, H = 1400, 1810
FACE = (220, 1072, 960, 296)  # where a faceplate sits: x, y, width, height
TRAY = (232, 1396, 936, 196)
PRINT, HALO = "#ff7a70", "#ff2f26"
UNLIT = "#c4c8cc"  # the same print by day
LIGHTS = []  # what shines at night, on a layer of its own

def shines(day, night):
    """Draws the first and keeps the second for the lights."""
    LIGHTS.append(night); return day

def radial(id, stops, cx=.5, cy=.5, r=.5):
    s = "".join(f'<stop offset="{o}" stop-color="{c}"' + (f' stop-opacity="{a[0]}"' if a else "") + "/>" for o, c, *a in stops)
    return f'<radialGradient id="{id}" cx="{cx}" cy="{cy}" r="{r}">{s}</radialGradient>'

def leather(id, freq, scale, seed):
    """Embossed grain: noise used as a height map and lit from above."""
    return (f'<filter id="{id}" x="0" y="0" width="100%" height="100%"><feTurbulence type="turbulence" baseFrequency="{freq}" numOctaves="2" seed="{seed}" result="n"/>'
            f'<feDiffuseLighting in="n" surfaceScale="{scale}" diffuseConstant="1" lighting-color="#fff" result="l"><feDistantLight azimuth="250" elevation="52"/></feDiffuseLighting></filter>')

DEFS = "".join([
    grad("skin", [(0, "#8d9196"), (.05, "#7c8085"), (.16, "#63666b"), (.34, "#4c4f53"), (.7, "#35373a"), (1, "#1b1c1e")]),
    grad("skinSide", [(0, "#000", .5), (.07, "#000", .16), (.16, "#000", 0), (.84, "#000", 0), (.93, "#000", .18), (1, "#000", .55)], 0, 0, 1, 0),
    grad("cowl", [(0, "#b2b7bd"), (.12, "#85898e"), (.4, "#5a5d61"), (1, "#45474b")]),
    grad("panel", [(0, "#46484b"), (.06, "#3b3d40"), (.5, "#333538"), (.85, "#292a2d"), (1, "#141516")]),
    grad("inset", [(0, "#3b3d40"), (.3, "#424447"), (1, "#35373a")]),
    grad("frame", [(0, "#2c2d30"), (.5, "#2a2b2e"), (1, "#1e1f21")]),
    grad("lipLight", [(0, "#0b0b0c"), (.5, "#55585c"), (1, "#a9adb2")]),
    grad("chamfer", [(0, "#1a1b1d"), (.5, "#5d6165"), (1, "#8f9499")]),
    grad("ventRim", [(0, "#4b4e52"), (.12, "#303235"), (.5, "#484b4f"), (.78, "#4b4e52"), (1, "#54575b")]),
    grad("chin", [(0, "#4b4e52"), (.5, "#404347"), (1, "#54575b")]),
    grad("ventBevel", [(0, "#1a1b1d"), (.5, "#3d3f43"), (.75, "#686c70"), (1, "#4b4e52")]),
    grad("slat", [(0, "#a4a9af"), (.1, "#6f7378"), (.4, "#2f3134"), (1, "#0a0a0b")]),
    grad("tab", [(0, "#b5babf"), (.2, "#83888e"), (.62, "#5f6368"), (.7, "#3c3f43"), (1, "#26282a")]),
    grad("wheel", [(0, "#0c0c0d"), (.25, "#54575b"), (.5, "#a6aaaf"), (.75, "#5a5d61"), (1, "#0c0c0d")]),
    grad("pad", [(0, "#55585c"), (.12, "#3d3f43"), (.8, "#303235"), (1, "#1a1b1d")]),
    grad("keyUp", [(0, "#8b929c"), (.12, "#666c75"), (.85, "#525760"), (1, "#3a3d43")]),
    grad("keyDown", [(0, "#4a4d52"), (.8, "#36383c"), (1, "#222326")]),
    grad("silver", [(0, "#55585c"), (.3, "#8b8f94"), (.7, "#c3c7cb"), (1, "#7b7f84")]),
    grad("handle", [(0, "#2a2c2f"), (.09, "#8b9095"), (.16, "#4a4d51"), (.2, "#6f7479"), (.34, "#54585c"), (.62, "#3a3d41"), (.88, "#26282b"), (1, "#0e0f10")], 0, 0, 1, 0),
    radial("lamp", [(0, "#ff9a86"), (.45, "#ff4a3c"), (1, "#f0202a")], cy=.66, r=.6),
    grad("hazard", [(0, "#f2384a"), (.55, "#dc1f33"), (1, "#b01226")]),
    grad("gloss", [(0, "#5f6a75"), (.06, "#1b1e22"), (.5, "#08090a"), (.94, "#0c0d0e"), (1, "#3c4046")]),
    grad("hole", [(0, "#020202"), (.25, "#0a0a0b"), (1, "#040405")]),
    grad("back", [(0, "#151617"), (.4, "#1e1f21"), (1, "#121314")]),
    grad("steel", [(0, "#4e5b66"), (.5, "#8fa3b3"), (1, "#38424a")]),
    grad("plug", [(0, "#fffaf2"), (.5, "#e4dccf"), (1, "#b3aa9c")]),
    grad("wall", [(0, "#050506"), (.6, "#3a3d40"), (1, "#6b7075")]),
    grad("mat", [(0, "#000"), (.4, "#0d0e0f"), (1, "#2b2d30")]),
    grad("lip", [(0, "#8f98a2"), (.3, "#747c85"), (1, "#4c5157")]),
    grad("cover", [(0, "#101112"), (.2, "#2b2c2f"), (.7, "#36383b"), (1, "#1c1d1f")]),
    radial("plate", [(0, "#2a2b2d"), (.62, "#242527"), (.92, "#1b1c1e"), (1, "#101112")]),
    grad("plateLit", [(0, "#fff", .02), (.45, "#fff", .03), (1, "#fff", .2)], 1, 0, 0, 1),
    grad("dish", [(0, "#0f1011"), (.5, "#232426"), (1, "#3b3d40")]),
    grad("fade", [(0, "#eef1f4"), (.55, "#eef1f4", .7), (1, "#eef1f4", 0)]),
    grad("rimLit", [(0, "#a4a8ad", 0), (.5, "#a4a8ad", .15), (1, "#a4a8ad", .9)], 0, 0, 1, 1),
    radial("dusk", [(0, "#fff", .3), (1, "#fff", 0)]),
    radial("spill", [(0, HALO, .1), (.5, HALO, .15), (.68, HALO, .09), (1, HALO, 0)]),
    # the hour: what the light outside does to every colour
    grad("sunset", [(0, "#ffcb98"), (.45, "#d99a7c"), (1, "#7d6580")], 0, 0, .55, 1),
    grad("lastSun", [(0, "#ffb45e", 0), (.42, "#ffb45e", .1), (.5, "#ffc67c", .5), (.58, "#ffb45e", .1), (1, "#ffb45e", 0)], 0, 0, .5, 1),
    grad("moon", [(0, "#6b7b98"), (.3, "#505d77"), (1, "#3c4659")]),
    '<pattern id="diamonds" width="13" height="9" patternUnits="userSpaceOnUse"><path d="M0 0L13 9M13 0L0 9" stroke="#7b8085" stroke-width="1.3" opacity=".55"/><path d="M0 1.500L13 10.500M13 1.500L0 10.500" stroke="#000" stroke-width="1.3" opacity=".6"/></pattern>',
    leather("coarse", ".17 .2", 1.5, 11), leather("fine", ".5", .8, 4),
    '<filter id="b2" x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="2.2"/></filter>',
    '<filter id="b6" x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="6"/></filter>',
    '<filter id="b14" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="14"/></filter>',
    '<filter id="b30" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="30"/></filter>',
    f'<clipPath id="all"><rect width="{W}" height="{H}" rx="44"/></clipPath>',
])

def rr(x, y, w, h, r, fill, extra=""):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{fill}" {extra}/>'

def at(cx, cy, r, deg):
    """A point on a circle; 0 is up, clockwise."""
    a = math.radians(deg - 90); return cx + r * math.cos(a), cy + r * math.sin(a)

def arc(cx, cy, r, a, b, move="M"):
    (x0, y0), (x1, y1) = at(cx, cy, r, a), at(cx, cy, r, b)
    return f'{move}{x0:.1f} {y0:.1f}A{r} {r} 0 {int(abs(b - a) > 180)} {int(b > a)} {x1:.1f} {y1:.1f}'

def printed(d, width=2.6, fill="none"):
    """Backlit print with a faint halo."""
    line = lambda ink: f'<path d="{d}" fill="{fill}" stroke="{ink}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/>'
    return shines(line(UNLIT), f'<path d="{d}" fill="{fill}" stroke="{HALO}" stroke-width="{width + 6}" opacity=".6" filter="url(#b6)"/>' + line(PRINT))

def label(s, x, y, size):
    t = lambda c, w: text(s, x, y, size, c, "dash", "middle", stretch=.9, bold=w)
    return shines(t(UNLIT, .5), f'<g filter="url(#b6)" opacity=".65">{t(HALO, 3)}</g>' + t(PRINT, .5))

SHOULDER = "M30 1810V760Q34 520 74 392Q106 24 360 22Q560 22 612 214Q636 306 700 306Q764 306 788 214Q840 22 1040 22Q1294 24 1326 392Q1366 520 1370 760V1500Q1366 1640 1300 1700L1262 1810Z"
PANEL = "M92 590Q92 548 134 548H1266Q1308 548 1308 590L1292 1636Q1290 1664 1262 1664H138Q110 1664 108 1636Z"

def surface():
    o = [rr(0, 0, W, H, 0, "url(#skin)"), '<ellipse cx="700" cy="150" rx="420" ry="240" fill="url(#dusk)"/>',
         # open tray on top of the dashboard
         '<path d="M190 0L206 14Q212 20 222 20H1180Q1190 20 1194 12L1200 0Z" fill="#1b1c1e"/><path d="M200 20.500H1192" stroke="#d3d7db" stroke-width="2.4" opacity=".6"/>',
         f'<path d="{SHOULDER}" fill="none" stroke="#000" stroke-width="34" opacity=".42" filter="url(#b14)"/><path d="{SHOULDER}" fill="url(#skin)"/>']
    for cx in (360, 1040):  # the moulding rises around each vent and catches the light
        o.append(f'<clipPath id="k{cx}"><rect x="{cx - 270}" y="0" width="540" height="330"/></clipPath><g clip-path="url(#k{cx})"><circle cx="{cx}" cy="262" r="236" fill="none" stroke="url(#cowl)" stroke-width="26" filter="url(#b6)"/>'
                 f'<path d="{arc(cx, 262, 243, -80, 80)}" fill="none" stroke="url(#fade)" stroke-width="5" opacity=".5" filter="url(#b2)"/></g>')
    o.append('<path d="M0 838H30M1370 838H1400" stroke="#000" stroke-width="4" opacity=".6"/><path d="M0 842H30M1370 842H1400" stroke="#8d9196" stroke-width="1.5" opacity=".5"/>')
    return "".join(o)

def grain():
    return (f'<rect width="{W}" height="{H}" filter="url(#coarse)" style="mix-blend-mode:soft-light" opacity=".7"/>'
            f'<rect width="{W}" height="{H}" fill="url(#skinSide)"/>')

def vent(cx, cy=262, r=206):
    id = f"v{cx}"; inner = r - 24; cut = cy + 116
    o = [f'<circle cx="{cx}" cy="{cy + 5}" r="{r + 5}" fill="#000" opacity=".6" filter="url(#b6)"/><circle cx="{cx}" cy="{cy}" r="{r + 1}" fill="#0a0a0b"/>',
         f'<circle cx="{cx}" cy="{cy}" r="{r - 2}" fill="url(#ventRim)"/><circle cx="{cx}" cy="{cy}" r="{r - 13}" fill="none" stroke="url(#ventBevel)" stroke-width="19"/>',
         f'<clipPath id="{id}"><path d="M{cx - 200} {cy - 200}H{cx + 200}V{cut}H{cx - 200}Z"/></clipPath><clipPath id="{id}c"><circle cx="{cx}" cy="{cy}" r="{inner}"/></clipPath>',
         f'<g clip-path="url(#{id})"><circle cx="{cx}" cy="{cy}" r="{inner}" fill="#020203"/><g clip-path="url(#{id}c)">']
    for i in range(6):
        y = cy - 152 + i * 48; b = 5 + i * 1.2
        o.append(f'<path d="M{cx - 190} {y + b}Q{cx} {y - b} {cx + 190} {y + b}V{y + b + 17}Q{cx} {y + 11} {cx - 190} {y + b + 17}Z" fill="url(#slat)"/>')
    o += [f'<path d="M{cx - 34} {cy - 170}v9q0 4 4 4h22" fill="none" stroke="#3a3d40" stroke-width="3"/>',
          f'<circle cx="{cx}" cy="{cy}" r="{inner - 4}" fill="none" stroke="#000" stroke-width="22" opacity=".55" filter="url(#b6)"/></g></g>',
          f'<g clip-path="url(#{id}c)"><path d="M{cx - 200} {cut + 1}H{cx + 200}" stroke="#a5a9ae" stroke-width="2" opacity=".55"/></g>']
    # direction tab
    o += [rr(cx - 76, cy - 14, 156, 34, 6, "#000", 'opacity=".75" filter="url(#b6)"'), f'<path d="M{cx - 72} {cy - 28}Q{cx} {cy - 34} {cx + 72} {cy - 28}Q{cx + 77} {cy - 27} {cx + 76} {cy - 21}L{cx + 73} {cy + 5}Q{cx} {cy} {cx - 73} {cy + 5}L{cx - 76} {cy - 21}Q{cx - 77} {cy - 27} {cx - 72} {cy - 28}Z" fill="url(#tab)"/>']
    # flow wheel in its slot, on a piece of one colour with the rim
    dx = math.sqrt((r - 3) ** 2 - 116 ** 2)
    o.append(f'<path d="M{cx - dx:.1f} {cut}H{cx + dx:.1f}A{r - 3} {r - 3} 0 0 1 {cx - dx:.1f} {cut}Z" fill="url(#chin)"/><path d="M{cx - 141} {cut + 1}H{cx + 141}" stroke="#9da1a6" stroke-width="2" opacity=".6"/>')
    ribs = "".join(f"M{cx + x:.1f} {cy + 130}V{cy + 162}" for x in (64 * math.sin(math.radians(a)) for a in range(-80, 81, 10)))
    o += [rr(cx - 82, cy + 128, 164, 37, 3, "#17181a"), rr(cx - 82, cy + 128, 164, 37, 3, "none", 'stroke="#75797d" stroke-width="1.3" opacity=".6"'),
          rr(cx - 69, cy + 125, 138, 42, 9, "#050506"), rr(cx - 66, cy + 127, 132, 38, 8, "url(#wheel)"), f'<path d="{ribs}" stroke="#0a0a0b" stroke-width="3" opacity=".75"/>',
          text("0", cx - 107, cy + 153, 26, "#d9dcdf", "dash", "middle", stretch=.9),
          symbol(cx + 107, cy + 143, .74, SEATED + HEAD, AHEAD, ink="#d9dcdf", lit=False)]
    return "".join(o)

def hazard(cx=700, y=352):
    tri = lambda g, r: rpoly([(cx, y + g * 1.9), (cx + 84 - g * 1.65, y + 148 - g), (cx - 84 + g * 1.65, y + 148 - g)], r)
    mark = lambda k: rpoly([(cx, y + 101 - 26 * k), (cx + 25 * k, y + 101 + 17 * k), (cx - 25 * k, y + 101 + 17 * k)], 2)
    printed(mark(1), 3.6); printed(mark(.42), 3)
    return (f'<path d="{tri(-5, 16)}" fill="#000" opacity=".7" filter="url(#b2)"/><path d="{tri(0, 15)}" fill="#090909"/><g id="hazard"><path d="{tri(5, 13)}" fill="url(#hazard)"/>'
            f'<path d="{tri(8, 12)}" fill="none" stroke="#ff8d98" stroke-width="2.4" opacity=".65"/><path d="{mark(1)}" fill="none" stroke="#ffd9dc" stroke-width="3.6"/><path d="{mark(.42)}" fill="none" stroke="#ffd9dc" stroke-width="3"/></g>')

def hazard_lit(cx=700, y=352):
    """The button with its lamp on, to lay over the other one."""
    tri = lambda g, r: rpoly([(cx, y + g * 1.9), (cx + 84 - g * 1.65, y + 148 - g), (cx - 84 + g * 1.65, y + 148 - g)], r)
    mark = lambda k: rpoly([(cx, y + 101 - 26 * k), (cx + 25 * k, y + 101 + 17 * k), (cx - 25 * k, y + 101 + 17 * k)], 2)
    line = lambda ink, w, extra="": "".join(f'<path d="{mark(k)}" fill="none" stroke="{ink}" stroke-width="{w}" {extra}/>' for k in (1, .42))
    return (f'<path d="{tri(5, 13)}" fill="{HALO}" opacity=".5" filter="url(#b14)"/><path d="{tri(5, 13)}" fill="url(#lamp)"/>'
            f'<path d="{tri(8, 12)}" fill="none" stroke="#ffc2b8" stroke-width="2.4" opacity=".8"/>'
            + line("#fff", 9, 'opacity=".7" filter="url(#b6)"') + line("#fff8f4", 4))

def panel():
    bezel = rpoly([(172, 588), (1228, 588), (1226, 1002), (174, 1002)], 34)
    return (f'<path d="{PANEL}" fill="none" stroke="#000" stroke-width="12" opacity=".55" filter="url(#b2)"/><path d="{PANEL}" fill="url(#panel)" stroke="#060607" stroke-width="4"/>'
            f'<path d="M112 1630L97 592Q98 553 136 553H1264Q1302 553 1303 592" fill="none" stroke="#8c9095" stroke-width="1.8" opacity=".6"/>'
            f'<path d="{bezel}" fill="url(#inset)"/><path d="{bezel}" fill="none" stroke="#000" stroke-width="5" opacity=".5" filter="url(#b2)"/><path d="{bezel}" fill="none" stroke="url(#lipLight)" stroke-width="3"/>'
            f'<clipPath id="pc"><path d="{PANEL}"/></clipPath><g clip-path="url(#pc)"><rect x="90" y="546" width="1220" height="1120" filter="url(#fine)" style="mix-blend-mode:soft-light" opacity=".5"/></g>')

# Symbols, traced from close-up photos and centred on 0,0.
WAVES = "".join(f"M{x} {{top}}q3 3.300 0 6.600t0 6.600t0 {{tail}}" for x in (-7.3, -.8, 5.7))
REAR_WINDOW = "M-15.500 -10.500H15Q18.500 -10.500 18.700 -7L19 7Q19 10.500 15.500 10.500H-15Q-18.500 10.500 -18.700 7L-19 -7Q-19 -10.500 -15.500 -10.500Z" + WAVES.format(top=-5, tail=6)
WINDSCREEN = "M-14.500 -5Q0 -15.500 15.500 -4.500L8.500 9Q-1 4.500 -11 8.500Z" + WAVES.format(top=-6, tail=5.4)
RECIRCULATE = "M-10 -8C-3 -12.500 12 -11.500 19 -5.500C25.500 0 23 6.500 14 9.500C4 12.500 -8 11.500 -15.500 9.500L-17.500 13.500L-24.500 1L-15 -6L-14 -1C-8 4.500 6 5.500 12 .5C16.500 -4 13 -8 7 -9.500"
SEATED = "M10.500 -6.500Q12.500 -8 15.500 -6.500Q17 -5.500 16.800 -3L15.500 8.500Q14.500 14.500 8 14.500L-1 14L-10 19Q-14 21 -15.500 18Q-16.500 15 -13 13L-5 8.500Q-3.500 7.800 -1.500 8L5 8.300Z"
HEAD = "M15.700 -14a3.700 3.700 0 1 1 -7.400 0a3.700 3.700 0 1 1 7.400 0Z"
AHEAD = "M-18 -12.500H-10.500V-15.500L-2.500 -9.500L-10.500 -3.500V-6.500H-18Z"  # a fat arrow at the chest
DOWN = "M-13.500 -11.500H-6.500V-4H-3.500L-10 4L-16.500 -4H-13.500Z"  # and one at the feet

THERMOMETER = "M-1.900 -12.500Q-1.900 -14 0 -14Q1.900 -14 1.900 -12.500V6.200A4 4 0 1 1 -1.900 6.200Z"
DEGREES = "M4 -8.500H7.600M4 -4H7.600M4 .5H7.600"

def symbol(cx, cy, s, line="", solid="", width=2.1, ink=UNLIT, lit=True):
    halo = f'<g fill="none" stroke="{HALO}" stroke-width="{width + 4}" opacity=".6" filter="url(#b6)"><path d="{line}{solid}"/></g>'
    draw = lambda ink, under="": (f'<g transform="translate({cx:.1f} {cy:.1f}) scale({s})" stroke-linecap="round" stroke-linejoin="round">{under}'
                                  f'<path d="{line}" fill="none" stroke="{ink}" stroke-width="{width}"/><path d="{solid}" fill="{ink}" stroke="{ink}" stroke-width=".8"/></g>')
    return shines(draw(ink), draw(PRINT, halo)) if lit else draw(ink)

def fan(cx, cy, s):
    """Four round blades."""
    blades = "".join(f'<g transform="rotate({a})"><ellipse cx="1.600" cy="-7.400" rx="4.700" ry="4"/><path d="M-1.300 0L-2.600 -6.500H2L1 0Z"/></g>' for a in (12, 102, 192, 282))
    draw = lambda ink, under="": f'<g transform="translate({cx:.1f} {cy:.1f}) scale({s})">{under}<g fill="{ink}">{blades}</g><circle r="1.500" fill="#1c1d1f"/></g>'
    return shines(draw(UNLIT), draw(PRINT, f'<circle r="11" fill="{HALO}" opacity=".5" filter="url(#b6)"/>'))

def knob(cx, cy, r, turn, marks, tail=.65):
    """Marks are printed on the ring; the handle turns over them."""
    a, b, l, e = r * .185, r * .215, r * .62, r * tail
    handle = (f"M{cx - a} {cy - l * .84}Q{cx - a} {cy - l} {cx - a * .45} {cy - l * 1.02}Q{cx} {cy - l * 1.05} {cx + a * .45} {cy - l * 1.02}Q{cx + a} {cy - l} {cx + a} {cy - l * .84}"
              f"Q{cx + b * 1.18} {cy} {cx + a * .92} {cy + e * .86}Q{cx + a * .85} {cy + e} {cx + a * .4} {cy + e * 1.02}H{cx - a * .4}Q{cx - a * .85} {cy + e} {cx - a * .92} {cy + e * .86}Q{cx - b * 1.18} {cy} {cx - a} {cy - l * .84}Z")
    groove_ = f"M{cx - a * .68} {cy - l * .93}Q{cx - b * .82} {cy} {cx - a * .62} {cy + e * .93}"  # between the lit flank and the top
    flip = f' transform="translate({2 * cx} 0) scale(-1 1)"' if 135 < turn < 315 else ""  # the light stays above left
    py, pl = cy - l * .84, r * .2
    dish = r * .62
    pointer = lambda ink, core: rr(cx - 3.2, py, 6.4, pl, 3.2, ink) + rr(cx - 1.4, py + 2, 2.8, pl - 4, 1.4, core)
    LIGHTS.insert(0, f'<circle cx="{cx}" cy="{cy}" r="{r + 70}" fill="url(#spill)"/>')  # on the plastic around it
    LIGHTS.append(f'<g transform="rotate({turn} {cx} {cy})">' + rr(cx - 6, py - 3, 12, pl + 6, 6, HALO, 'opacity=".8" filter="url(#b6)"') + pointer("#ff5a50", "#ffd0ca") + "</g>")
    return (f'<circle cx="{cx}" cy="{cy + 4}" r="{r + 6}" fill="#000" opacity=".55" filter="url(#b6)"/><circle cx="{cx}" cy="{cy}" r="{r + 2}" fill="#0a0a0b"/><circle cx="{cx}" cy="{cy}" r="{r - 2}" fill="none" stroke="url(#silver)" stroke-width="4.500"/>'
            f'<circle cx="{cx}" cy="{cy}" r="{r - 5}" fill="url(#plate)"/><circle cx="{cx}" cy="{cy}" r="{r - 5}" fill="url(#plateLit)"/><circle cx="{cx}" cy="{cy}" r="{r - 6}" fill="none" stroke="#000" stroke-width="3" opacity=".7"/>'
            f'<circle cx="{cx}" cy="{cy}" r="{dish}" fill="url(#dish)"/><circle cx="{cx}" cy="{cy}" r="{dish}" fill="none" stroke="url(#rimLit)" stroke-width="2.4"/>{marks}'
            f'<g transform="rotate({turn} {cx} {cy})"><path d="{handle}" fill="#000" stroke="#000" stroke-width="8" opacity=".6" filter="url(#b6)"/><path d="{handle}" fill="url(#handle)" stroke="#08080a" stroke-width="1.500"{flip}/>'
            f'<g{flip}><path d="{groove_}" fill="none" stroke="#050506" stroke-width="2.600" opacity=".85"/><path d="{groove_}" fill="none" stroke="#d5d9dd" stroke-width="2" opacity=".55" transform="translate(3 0)" filter="url(#b2)"/></g>'
            + rr(cx - r * .05, py - 4, r * .1, pl + 8, r * .05, "#0a0a0b") + rr(cx - r * .05, py - 4, r * .1, pl + 8, r * .05, "none", 'stroke="#6c7075" stroke-width="1" opacity=".7"')
            + pointer("#a9adb2", UNLIT) + "</g>")

def climate():
    o = [rr(470, 616, 460, 112, 24, "#000", 'opacity=".6" filter="url(#b6)"'), rr(474, 616, 452, 106, 21, "#0c0c0d"), rr(476, 617, 448, 102, 20, "url(#pad)"),
         rr(476, 617, 448, 102, 20, "none", 'stroke="url(#chamfer)" stroke-width="2.4" opacity=".85"'), rr(584, 616, 232, 104, 3, "#08080a"),
         rr(587, 618, 112, 45, 2, "url(#keyUp)"), rr(701, 618, 112, 45, 2, "url(#keyUp)"), rr(587, 669, 226, 49, 2, "url(#keyDown)"), '<path d="M589 619.500H811" stroke="#c3cad3" stroke-width="1.6" opacity=".7"/>',
         '<circle cx="700" cy="667" r="19" fill="#0a0a0b"/><circle cx="700" cy="667" r="15" fill="#2e3033" stroke="#7b7f84" stroke-width="1.600"/><circle cx="700" cy="667" r="7" fill="#000"/>',
         symbol(642, 638, .88, REAR_WINDOW), symbol(760, 640, .88, RECIRCULATE), label("AC", 700, 709, 22), '<path d="M600 706h20" stroke="#6c7075" stroke-width="2.4"/>']
    x, y, r = 370, 842, 138; q = r * .77
    d = ""
    for s in (-1, 1):
        (x0, y0), (x1, y1), (x2, y2) = at(x, y, q, 15 * s), at(x, y, q, 113 * s), at(x, y, q + 17, 114 * s)
        d += f"M{x0:.1f} {y0 - 20:.1f}V{y0:.1f}" + arc(x, y, q, 15 * s, 113 * s, "L") + f"L{x2:.1f} {y2:.1f}"
    m = printed(d) + symbol(x, y - q - 7, 1.02, DEGREES, THERMOMETER, width=2.4)
    for a, paint, c in ((-137, "#3f7d9f", "#38a8ea"), (137, "#a8405a", "#ff2d55")):
        px, py = at(x, y, r * .8, a); dot = lambda c: f'<circle cx="{px:.1f}" cy="{py:.1f}" r="9" fill="{c}"/>'
        m += shines(dot(paint), f'<circle cx="{px:.1f}" cy="{py:.1f}" r="13" fill="{c}" opacity=".6" filter="url(#b6)"/>' + dot(c))
    o.append(knob(x, y, r, 221, m, .74))
    x, y, r = 700, 874, 114
    m = "".join(label(s, at(x, y, r * .8, a)[0], at(x, y, r * .8, a)[1] + 9, 24) for s, a in (("0", -60), ("1", -21), ("2", 2), ("3", 31), ("4", 61)))
    m += fan(*at(x, y, r * .8, -38), .92)
    o.append(knob(x, y, r, 31, m))
    x, y, r = 1022, 842, 140; q = r * .8; d = ""
    for k in range(4):
        a, b = 90 * k + 17, 90 * k + 73; (x0, y0), (x1, y1) = at(x, y, q, a), at(x, y, q, b)
        u, v = at(0, 0, 14, 90 * k), at(0, 0, 14, 90 * k + 90)
        d += f"M{x0 + u[0]:.1f} {y0 + u[1]:.1f}L{x0:.1f} {y0:.1f}" + arc(x, y, q, a, b, "L") + f"l{v[0]:.1f} {v[1]:.1f}"
    q += 3
    m = (printed(d) + symbol(x, y - q + 1, .95, WINDSCREEN) + symbol(x + q, y - 2, .82, SEATED + HEAD, AHEAD) + symbol(x, y + q - 3, .82, SEATED + HEAD, DOWN)
         + symbol(x - q - 1, y + 7, .74, SEATED + HEAD, DOWN) + symbol(x - q - 4, y - 15, .56, WINDSCREEN, width=2.6))
    o.append(knob(x, y, r, 90, m))
    return "".join(o)

def slot():
    """The radio cage without its faceplate, and the tray below."""
    x, y, w, h = FACE; tx, ty, tw, th = TRAY
    frame = rpoly([(160, 1034), (1240, 1034), (1222, 1638), (178, 1638)], 40); opening = rpoly([(196, 1052), (1204, 1052), (1188, 1616), (212, 1616)], 20)
    o = [f'<path d="{frame}" fill="url(#frame)"/><path d="{frame}" fill="none" stroke="#000" stroke-width="6" opacity=".6" filter="url(#b2)"/><path d="{frame}" fill="none" stroke="url(#chamfer)" stroke-width="2.600" opacity=".9"/>',
         f'<path d="{opening}" fill="#0d0e0f" stroke="#000" stroke-width="5"/><path d="M203 1066L219 1600M1197 1066L1181 1600" stroke="#7d8186" stroke-width="4" opacity=".6"/><path d="{opening}" fill="none" stroke="#6b6f74" stroke-width="1.500" opacity=".5"/>']
    # cage
    o += [rr(x - 10, y - 9, w + 20, h + 16, 9, "url(#gloss)"), rr(x - 9, y - 8, w + 18, h + 14, 8, "none", 'stroke="#8fa9bd" stroke-width="1.6" opacity=".55"'),
          f'<path d="M{x - 6} {y + 6}V{y + h - 6}" stroke="#7ea0ba" stroke-width="5" opacity=".7"/><path d="M{x + w + 6} {y + 6}V{y + h - 6}" stroke="#8fb4d0" stroke-width="5" opacity=".85"/>',
          rr(x + 6, y + 8, w - 12, h - 18, 6, "url(#hole)")]
    # back plate with fixings
    o += [f'<path d="M{x + 66} {y + 62}H{x + w - 66}L{x + w - 48} {y + h - 34}H{x + 48}Z" fill="url(#back)"/><path d="M{x + 66} {y + 62}H{x + w - 66}" stroke="#3d4044" stroke-width="2"/>',
          f'<path d="M{x + 12} {y + 14}L{x + 66} {y + 62}L{x + 48} {y + h - 34}L{x + 12} {y + h - 14}Z" fill="#0b0b0c"/><path d="M{x + w - 12} {y + 14}L{x + w - 66} {y + 62}L{x + w - 48} {y + h - 34}L{x + w - 12} {y + h - 14}Z" fill="#08080a"/>',
          f'<path d="M{x + 12} {y + h - 14}L{x + 48} {y + h - 34}H{x + w - 48}L{x + w - 12} {y + h - 14}Z" fill="#161719"/><path d="M{x + 14} {y + h - 12}H{x + w - 14}" stroke="#6b6f74" stroke-width="2" opacity=".7"/>']
    for sx, side in ((x + 32, 1), (x + w - 32, -1)):  # spring catches
        o += [rr(sx - 9, y + 92, 18, 98, 4, "#050506"), f'<path d="M{sx - 5 * side} {y + 98}Q{sx + 9 * side} {y + 141} {sx - 5 * side} {y + 184}" fill="none" stroke="url(#steel)" stroke-width="5"/>',
              f'<circle cx="{sx}" cy="{y + 214}" r="7" fill="#3b444c"/><circle cx="{sx - 1.5}" cy="{y + 212.500}" r="3" fill="#a7b7c4"/>']
    o += [f'<circle cx="{x + 470}" cy="{y + 130}" r="6" fill="#070708"/><circle cx="{x + 469}" cy="{y + 129}" r="3" fill="#85898d"/>',
          rr(x + 330, y + 214, 74, 22, 3, "none", 'stroke="#303235" stroke-width="2"'), rr(x + w - 270, y + 176, 118, 62, 4, "none", 'stroke="#2d2f32" stroke-width="2"'),
          f'<path d="M{x + w - 256} {y + 190}h62m-62 12h44m-44 12h54" stroke="#3b3e41" stroke-width="2.500"/>']
    # the white connector
    cx, cy = x + 112, y + 176
    o += [rr(cx - 12, cy - 11, 186, 74, 6, "#040405"), rr(cx - 12, cy - 11, 186, 74, 6, "none", 'stroke="#3a3c40" stroke-width="1.6"'), rr(cx, cy, 162, 50, 5, "url(#plug)"), rr(cx + 9, cy + 12, 144, 27, 2, "#1b1613")]
    pins = "".join(f"M{cx + 16 + i * 10.9:.1f} {cy + 38.500}V{cy + 23}" for i in range(13))
    o += [f'<path d="{pins}" stroke="#e8d3a2" stroke-width="4.500"/><path d="{pins}" stroke="#fff6dc" stroke-width="1.500"/><path d="M{cx + 9} {cy + 13}H{cx + 153}" stroke="#000" stroke-width="2.500"/>',
          f'<path d="M{cx + 3} {cy + 2}H{cx + 159}" stroke="#fff" stroke-width="2" opacity=".85"/>']
    # storage tray with a rubber mat
    a, b, floor = ty + 2, ty + th, ty + th - 34
    o += [rr(x - 4, ty - 18, w + 8, 18, 3, "#2a2c2e"), f'<path d="M{x - 2} {ty - 17}H{x + w + 2}" stroke="#7b7f84" stroke-width="2" opacity=".7"/>',
          f'<path d="M{tx} {a}H{tx + tw}L{tx + tw - 10} {b}H{tx + 10}Z" fill="#020203"/>',
          f'<path d="M{tx + 104} {ty + 44}H{tx + tw - 104}L{tx + tw - 58} {floor}H{tx + 58}Z" fill="url(#mat)"/><path d="M{tx + 104} {ty + 44}H{tx + tw - 104}L{tx + tw - 58} {floor}H{tx + 58}Z" fill="url(#diamonds)" opacity=".5"/>',
          f'<path d="M{tx} {a}L{tx + 104} {ty + 44}L{tx + 58} {floor}L{tx + 10} {b}Z" fill="url(#wall)" opacity=".75"/><path d="M{tx + tw} {a}L{tx + tw - 104} {ty + 44}L{tx + tw - 58} {floor}L{tx + tw - 10} {b}Z" fill="url(#wall)" opacity=".4"/>',
          f'<path d="M{tx + 58} {floor}H{tx + tw - 58}L{tx + tw - 10} {b}H{tx + 10}Z" fill="url(#lip)"/><path d="M{tx + 58} {floor}H{tx + tw - 58}" stroke="#c9d0d8" stroke-width="2" opacity=".7"/>',
          f'<rect x="{tx}" y="{a}" width="{tw}" height="80" fill="#000" opacity=".55" filter="url(#b14)"/>']
    return "".join(o)

def lower():
    """Ashtray and 12 V socket under the panel."""
    sx, sy = 1112, 1756
    ring = lambda c, w=5, extra="": f'<circle cx="{sx}" cy="{sy}" r="41" fill="none" stroke="{c}" stroke-width="{w}" {extra}/>'
    return ('<path d="M96 1668H1304L1262 1810H140Z" fill="#141516"/><path d="M130 1674H284V1810H168Z" fill="#232427"/><path d="M290 1674H960V1810H290Z" fill="url(#cover)"/><path d="M966 1674H1284L1246 1810H966Z" fill="#26272a"/>'
            '<path d="M292 1676H958M968 1676H1280" stroke="#686c70" stroke-width="1.600" opacity=".5"/><path d="M340 1764Q625 1722 910 1764Q625 1830 340 1764Z" fill="#161719"/><path d="M340 1764Q625 1830 910 1764" fill="none" stroke="#a3a7ac" stroke-width="4" opacity=".7"/>'
            '<ellipse cx="700" cy="1668" rx="620" ry="26" fill="#000" opacity=".8" filter="url(#b14)"/>'
            f'<circle cx="{sx}" cy="{sy}" r="45" fill="#0a0a0b"/>' + shines(ring("#5c2b29"), ring(HALO, 12, 'opacity=".6" filter="url(#b14)"') + ring(HALO, 7, 'opacity=".6" filter="url(#b6)"') + ring("#ff4a3e")) +
            f'<circle cx="{sx}" cy="{sy}" r="34" fill="none" stroke="url(#silver)" stroke-width="8"/><circle cx="{sx}" cy="{sy}" r="29" fill="#0c0c0d"/>{text("12V", sx, sy + 8, 24, "#9da1a6", anchor="middle")}')

HOURS = {"": "", "-dusk": f'<rect width="{W}" height="{H}" fill="url(#sunset)" style="mix-blend-mode:multiply"/><rect width="{W}" height="{H}" fill="url(#lastSun)" style="mix-blend-mode:soft-light"/>',
         "-night": f'<rect width="{W}" height="{H}" fill="url(#moon)" style="mix-blend-mode:multiply"/>'}

def main(out):
    """One drawing per hour, and the lights."""
    LIGHTS.clear()
    body = surface() + grain() + vent(360) + vent(1040) + hazard() + lower() + panel() + climate() + slot()
    drawings = {f"dash{hour}": body + shade for hour, shade in HOURS.items()} | {"lights": "".join(LIGHTS), "hazard": hazard_lit()}
    for name, drawing in drawings.items():
        (Path(out) / f"{name}.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}"><defs>{DEFS}</defs>{drawing}</svg>')

def assets():
    """The pictures the app shows. The dashboard never changes shape, so it needs no vectors at run time."""
    ui = Path(__file__).parent.parent / "ui"; (ui / "dash").mkdir(exist_ok=True)
    run = lambda *a: subprocess.run([str(x) for x in a], check=True)
    with tempfile.TemporaryDirectory() as t:
        t = Path(t); main(t)
        for name in (*(f"dash{hour}" for hour in HOURS), "lights"):
            run("rsvg-convert", t / f"{name}.svg", "-o", t / f"{name}.png")
            for end, size in (("", "100%"), ("-small", "774x")):
                if name == "lights":
                    run("magick", t / "lights.png", "-resize", size, "-strip", "-define", "png:compression-level=9", ui / "dash" / f"lights{end}.png")
                else:
                    run("magick", t / f"{name}.png", "-background", "black", "-flatten", "-resize", size, "-strip", "-sampling-factor", "4:4:4", "-quality", "92", ui / "dash" / f"{name}{end}.jpg")
        run("rsvg-convert", t / "hazard.svg", "-o", t / "hazard.png")
        run("magick", t / "hazard.png", "-crop", "280x250+560+300", "+repage", "-strip", "-define", "png:compression-level=9", ui / "dash" / "hazard.png")
        unlit_face = red.recolour(red.svg(red.face("Pioneer") + red.LCD_GLASS), red.unlit)
        for name, picture, width in (("off", unlit_face, 1120), ("thumb", red.svg(red.face("Pioneer") + red.lcd("PIONEER")), 480)):
            (t / "f.svg").write_text(picture)
            run("rsvg-convert", "-w", width, t / "f.svg", "-o", t / "f.png")
            run("magick", t / "f.png", "-strip", "-define", "png:compression-level=9", ui / "red" / f"{name}.png")
        run("magick", "-size", "560x228", "xc:none", "-fill", "black", "-draw", "roundrectangle 44,44 516,184 8,8", "-blur", "0x13", "-strip", ui / "dash" / "shadow.png")

if __name__ == "__main__":
    main(*sys.argv[1:]) if sys.argv[1:] else assets()
