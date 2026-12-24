"""The Sony CDX-G1200U's face, traced over its product photograph. Units: the photograph's, 2058x651; `PLACE`
brings them to the 1848x570 grid."""
import math
from fontTools.pens.svgPathPen import SVGPathPen
from silver_face import CAP, FONTS, blur, grad, path, text
from philips_face import circle, rect

W, H = 1848, 570
K, DX, DY = .9023, 4.5, 3.6
PLACE = f"translate({-DX} {-DY}) scale({K})"
RED, HOT, GREY, WHITE = "#a81622", "#ff2d3c", "#8b8b8e", "#e9e8ec"
KNOB = (371.5, 330)

def placed(body): return f'<g transform="{PLACE}">{body}</g>'

FRAME = rect(5, 4, 2053, 636, 44)
HOLE = (75, 49, 1983, 599)
FACE = "M134 72Q106 74 106 112V528Q106 556 136 566H1918Q1948 560 1950 530V112Q1949 80 1924 72Z"
SLOT = "M258 72Q300 122 345 160Q380 191 430 191H1628Q1680 190 1710 160L1794 74V72Z"
GLASS = "M530 192.500H1534L1622 284Q1626 288 1626 294V346Q1626 352 1622 356L1526 454H542L489 403Q512 368 511 326Q509 280 480 243Z"
SRC = "M136 72H257L346 160Q382 191 430 191.500H526L478 242L371 330L296 222Z"
MODE = "M136 566L282 430L371 330L500 457.500H424Q360 460 318 505L262 566Z"
IR = "M262 566L318 505Q360 460 424 457.500H505L575 530Q594 546 616 546H1448Q1478 545 1498 522L1558 458H1640Q1702 462 1738 496L1800 566Z"
ROW = "M489 403L542 454.500H1526L1562 458L1498 522Q1478 545 1448 546H616Q594 546 575 530L472 425Z"
NEXT = "M1794 72H1922L1734 264H1716L1656 292L1626 286L1536 191.500H1628Q1680 190 1710 160Z"
PREV = "M1626 352L1656 345L1680 356L1744 378L1922 566H1800L1738 496Q1702 462 1640 457.500H1524Z"
LEFT = "M134 74Q108 78 108 112V528Q108 552 134 562L290 420V230Z"
RIGHT = "M1924 74Q1948 82 1948 112V528Q1948 552 1920 562L1746 378V264Z"
PTY = "M116 278Q116 271 124 270H250V373H122Q116 372 116 364Z"
COVER = "M1658 306Q1662 294 1704 281Q1742 270 1776 268.500H1916Q1930 269 1930 281V360Q1930 372.500 1916 372.500H1760Q1728 369 1684 355Q1658 346 1657 330Z"
BASS = "M912 467H1146.500Q1147 471 1144 475L1118 506Q1111 512.500 1102 512.500H957Q948 512.500 942 506L915 475Q911 471 912 467Z"
JACK = (1625.5, 505)
LOGO = "M970 202V212H966.6Q963.5 204.700 952 204.700Q941.8 204.700 941.8 208.300Q941.8 211.300 947 211.600C955 212 961 213 966 214.300Q972.2 217 972.2 222.500C972.2 229.500 964 233.600 955 233.600C948 233.600 944 232 940.3 230.200L939.6 232.800H934.7V220.500H939Q941 228.800 955 228.800Q964.2 228.800 964.2 224.300Q964.2 221 957 220.800C949 220.300 944 219.800 940 218.300Q933.8 215 933.8 210C933.8 203 943 200 951.5 200C957 200 962 201.500 965.6 203.600L966.2 202Z" \
    "M978.6 217A22.9 17 0 0 1 1024.4 217A22.9 17 0 0 1 978.6 217ZM988.6 217A12.9 12.500 0 0 0 1014.4 217A12.9 12.500 0 0 0 988.6 217Z" \
    "M1027.8 201.800H1046.7L1063 219.800V206.100H1056.8V201.800H1074.7V206.100H1069.3V232.100H1061.6L1039.5 211.900V228.200H1046V232.100H1027.8V228.200H1034.1V206.100H1027.8Z" \
    "M1077.7 201.800H1098.8V206.100H1095.3L1102.6 214.800L1109.5 206.100H1106.4V201.800H1123.2V206.100H1118.7L1105.9 221.100V228.200H1111.2V232.100H1090.3V228.200H1095.8V221.100L1082.7 206.100H1077.7Z"
# The keys 1 to 6, by their upper edge; those on the right lean the other way.
KEYS = ((565, 645, 1), (680, 763, 1), (798, 883, 1), (1168, 1258, -1), (1283, 1378, -1), (1405, 1493, -1))
NUMBERS = (622.5, 742, 859, 1198, 1315, 1433)
# The red lines, and how wide they are.
LINES = (
    ("M170 82L298 213", 6.5), ("M168 553L286 437", 6.5), ("M474 427L575 530Q594 546 616 546H1448Q1478 545 1498 522L1552 460", 7),
    ("M1574 206L1614 243Q1624 251.500 1640 251.500H1702Q1722 251 1736 238L1888 88", 9.5), ("M1570 440L1613 395Q1624 387 1640 387H1702Q1722 387 1738 398L1886 550", 9.5),
)

DEFS = "".join([
    grad("frame", [(0, "#4c4c50"), (.07, "#545458"), (.2, "#48484c"), (.36, "#5c5c60"), (.47, "#77777b"), (.6, "#48484c"), (.72, "#2a2a2f"), (1, "#26262b")]),
    grad("rim", [(0, "#c9c9cc"), (.5, "#6d6d70"), (1, "#101012")]),
    grad("well", [(0, "#131315"), (.9, "#17171a"), (1, "#1f1f22")]),
    grad("lintel", [(0, "#1b1b1d"), (.07, "#58585b"), (.32, "#38383b"), (.6, "#262629"), (.62, "#111112"), (1, "#141415")]),
    grad("arm", [(0, "#75686a"), (.1, "#403c3f"), (.4, "#29292c"), (.7, "#2f2f32"), (1, "#39393c")]),
    grad("armLow", [(0, "#0f0f10"), (.4, "#1c1c1f"), (.75, "#38383c"), (.98, "#5a5a5d"), (1, "#8a8a8d")], 0, 340, 0, 566, True),
    grad("side", [(0, "#161618"), (.35, "#4d4d50"), (.75, "#737376"), (1, "#5a5a5d")], 0, 192, 0, 318, True),
    grad("ir", [(0, "#343438"), (.75, "#26262a"), (1, "#151517")]),
    grad("row", [(0, "#1a1a1d"), (.5, "#121214"), (.8, "#101012"), (1, "#19191b")]),
    grad("sky", [(0, "#121214"), (.28, "#262629"), (.5, "#59595d"), (.8, "#7b7b7f"), (1, "#87878b")], 0, 192, 0, 317.5, True),
    grad("ground", [(0, "#19191d"), (.5, "#17171b"), (1, "#242429")], 0, 317.5, 0, 454, True),
    grad("key", [(0, "#9b9b9e"), (.1, "#69696d"), (.14, "#4a4a4e"), (.5, "#38383b"), (.86, "#2b2b2e"), (1, "#18181a")]),
    grad("cover", [(0, "#8c8c8f"), (.1, "#606064"), (.4, "#434347"), (.7, "#2f2f33"), (1, "#141416")]),
    grad("pad", [(0, "#232326"), (1, "#36363a")]),
    grad("bass", [(0, "#7a2027"), (.35, "#93303a"), (1, "#6d1a22")]),
    grad("bassOn", [(0, "#e8313f"), (.4, "#ff7680"), (.6, "#f4626d"), (1, "#e23a48")]),
    grad("shade", [(0, "#000", .1), (.4, "#000", .45), (1, "#000", .1)]),
    grad("logo", [(0, "#ffffff"), (.5, "#e3f1f8"), (1, "#a9cfe2")]),
    '<pattern id="weave" width="46" height="40" patternUnits="userSpaceOnUse">' + "".join(rect((x + 11.5 * i) % 46 - s, 10 * i + .7, (x + 11.5 * i) % 46 - s + 22, 10 * i + 9.3, 1, f'fill="{c}"') + "".join(rect((x + 11.5 * i) % 46 - s, 10 * i + d, (x + 11.5 * i) % 46 - s + 22, 10 * i + d + .8, 0, 'fill="#000" opacity=".22"') for d in (3, 5.4, 7.6)) for i in range(4) for x, c in ((0, "#58585c"),) for s in (0, 46)) + "</pattern>",
    '<radialGradient id="collar" cx=".5" cy=".5" r=".5"><stop offset=".8" stop-color="#0b0b0c"/><stop offset=".9" stop-color="#1d1d1f"/><stop offset="1" stop-color="#101012"/></radialGradient>',
    f'<clipPath id="body"><path d="{FACE}"/></clipPath>', f'<clipPath id="glass"><path d="{GLASS}"/></clipPath>',
    blur("b1", 1), blur("b2", 2.2), blur("b4", 4.5), blur("b9", 10),
])

def label(s, x0, x1, y, cap, font="c", weight=.5, **k): return path(text(s, x0, x1, y, cap, font, **k), f'stroke-width="{weight}"')
def ink(colour, *parts): return f'<g fill="{colour}" stroke="{colour}">{"".join(parts)}</g>'

def around(s, radius, start, end, cap):
    """Letters standing around the knob, read clockwise; angles in degrees from the right."""
    f = FONTS["c"]; glyphs, names, k = f.getGlyphSet(), f.getBestCmap(), cap / CAP["c"] / f["head"].unitsPerEm
    wide = [glyphs[names[ord(ch)]].width * k for ch in s]
    room, at, out = (math.radians(end - start) * radius - sum(wide)) / (len(s) - 1), 0, []
    for ch, w in zip(s, wide):
        pen = SVGPathPen(glyphs, ntos=lambda v: f"{v:.1f}"); glyphs[names[ord(ch)]].draw(pen)
        a = start + math.degrees((at + w / 2) / radius); at += w + room
        out.append(f'<path transform="translate({KNOB[0]} {KNOB[1]}) rotate({a:.2f}) translate({radius} 0) rotate(90) scale({k:.5f} {-k:.5f}) translate({-w / 2 / k:.1f} 0)" d="{pen.getCommands()}"/>')
    return "".join(out)

def triangle(x0, x1, y, half): return f"M{x0} {y - half}L{x1} {y}L{x0} {y + half}Z"

def loop(x, y, k=1.0):
    """Two arrows chasing each other."""
    p = lambda a, b: f"{x + a * k:.1f} {y + b * k:.1f}"
    return path(f"M{p(-13, 1)}V{y - 1 * k:.1f}Q{p(-13, -6)} {p(-7, -6)}H{x + 6 * k:.1f}M{p(12, 1)}Q{p(12, 8)} {p(6, 8)}H{x - 11 * k:.1f}", f'fill="none" stroke-width="{3 * k}"') + path(f"M{p(4, -11.5)}L{p(14, -6)}L{p(4, -.5)}Z")

def once(x, y):
    """An arrow that goes back: repeat."""
    return path(f"M{x + 10} {y - 7}H{x - 7}Q{x - 11} {y - 7} {x - 11} {y - 2.5}Q{x - 11} {y + 2.5} {x - 7} {y + 2.500}H{x + 3}", 'fill="none" stroke-width="2"') + path(f"M{x + 1} {y - 3.5}L{x + 12} {y + 2.5}L{x + 1} {y + 8.5}Z")

def red_prints():
    """What is red by day, and lit by night."""
    lens = circle(188, 316.5, 9.5, 'fill="none" stroke-width="4"') + path("M194.500 323.500L203 332", 'fill="none" stroke-width="5"')
    back = path("M279 468.500H288Q295 468.500 295 476.500Q295 484.500 288 484.500H275", 'fill="none" stroke-width="4"') + path("M281 461V476L266 468.500Z")
    skip = lambda y0, y1, d: "".join(path(triangle(1358 + x, 1358 + x + 16 * d, y, 7)) for x, y in (((390, y0), (404, y0), (369, y1), (383, y1)) if d > 0 else ((402, y0), (388, y0), (423, y1), (409, y1))))
    bars = rect(1779.5, 155.5, 1781.500, 169.500) + rect(1748, 470, 1750, 484)
    eject = path("M1901 131L1915.500 115.500L1930 131Z") + rect(1902, 134.5, 1929, 141)
    return "".join([label("SRC", 265, 312, 174, 20), lens, label("EQ", 150, 179, 458, 21, weight=1), back, skip(162.5, 182.5, 1), skip(457, 477, -1), bars, eject, label("DSPL", 1857, 1916, 458.500, 19.5, weight=.9),
                    *(label(str(n + 1), x - (4 if n == 0 else 8), x + (4 if n == 0 else 8), 535, 18.5, "r", weight=.8) for n, x in enumerate(NUMBERS))])

def grey_prints():
    w = [label("PTY", 129.5, 167, 328, 17.5), around("PUSH ENTER/MENU", 156, -37.5, 33, 14)]
    w += [path("M584 430H598L591 445Z"), label("ALBUM", 615.5, 682, 445, 16), path("M701 445H716L708.500 430Z"), once(827, 437), label("55W", 976.5, 1042, 445, 15, "w", weight=1.6), label("x4", 1046, 1081, 445, 15, "w", weight=1.6), loop(1230, 437, .85),
          path(triangle(1447, 1467, 437, 8.5)), rect(1474, 429, 1480.500, 446), rect(1484.500, 429, 1491, 446)]
    usb = path("M1872 338V302M1872 326L1862.500 318V312M1872 331L1881.500 322V308", 'fill="none" stroke-width="2.200"') + circle(1872, 340, 5) + circle(1862.500, 311, 3.4) + rect(1878, 303, 1885, 309.500) + path("M1868 303L1872 295L1876 303Z")
    return "".join(w) + usb

def xplod():
    x0, x1, y0, y1 = 1498, 1579, 298, 342
    marks = [f"M{x0 + 6} {y0}H{x0 + 24}L{x0 + 31} {y0 + 12}H{x0 + 26}L{x0 + 20} {y0 + 4}H{x0 + 9}Z", f"M{x0 + 12} {y0 + 6}H{x0 + 18}L{x0 + 23} {y0 + 13}H{x0 + 14}L{x0 + 17} {y0 + 10}Z",
             f"M{x1 - 6} {y0}H{x1 - 24}L{x1 - 35} {y0 + 12}H{x1 - 29}L{x1 - 21} {y0 + 4}H{x1 - 9}Z", f"M{x1 - 12} {y0 + 6}H{x1 - 18}L{x1 - 24} {y0 + 13}H{x1 - 18}Z",
             f"M{x0 + 7} {y1}H{x0 + 14}L{x0 + 24} {y1 - 11}H{x0 + 29}L{x0 + 27} {y1}H{x0 + 22}V{y1 - 5}L{x0 + 17} {y1}Z", f"M{x1 - 7} {y1}H{x1 - 25}L{x1 - 35} {y1 - 11}H{x1 - 28}L{x1 - 21} {y1 - 4}H{x1 - 15}L{x1 - 21} {y1 - 11}H{x1 - 15}Z"]
    return "".join(path(m) for m in marks) + path(text("Xplod", x0, x1, 326, 11.5, "w"), 'stroke-width="2.200"') + rect(x1 - 27, 311.5, x1 - 17, 313.5)

def lines(colour, wider=0):
    return "".join(path(d, f'fill="none" stroke="{colour}" stroke-width="{w + wider}" stroke-linejoin="round"') for d, w in LINES)

def slab(n):
    x0, x1, lean = KEYS[n]
    d = 24 if n < 3 else -24
    return f"M{x0} 470H{x1}L{x1 + d} 498H{x0 + d}Z"

def small_keys():
    o = []
    for n in range(6):
        x0, x1, _ = KEYS[n]; d = 24 if n < 3 else -24
        o += [path(slab(n), 'fill="#000" stroke="#000" stroke-width="7" stroke-linejoin="round"'), path(slab(n), 'fill="url(#pad)"'), path(f"M{x0} 470.500H{x1}", 'fill="none" stroke="#6d6d71" stroke-width="1.300"')]
        if n > 2: o.append(path(f"M{x0} 470.500L{x0 + d} 498", 'fill="none" stroke="#a9a9ad" stroke-width="1.300" opacity=".8"'))
    for x in (658, 777, 893, 1144, 1262, 1383):
        d = 24 if x < 1000 else -24
        o += [path(f"M{x} 468.500H{x + 19}L{x + 19 + d} 499H{x + d}Z", 'fill="#1f1f22"'), path(f"M{x} 469H{x + 19}", 'fill="none" stroke="#8f8f93" stroke-width="1.300"')]
    return "".join(o)

def carbon():
    o = []
    for d in (LEFT, RIGHT):
        o += [path(d, 'fill="#161618"'), path(d, 'fill="url(#weave)" opacity=".55"'), path(d, 'fill="url(#shade)"')]
    # a plain corner at the top and the foot of each
    o += [path("M134 74Q108 78 108 112V156H218Z", 'fill="#3a3a3d" opacity=".55"'), path("M1924 74Q1948 82 1948 112V156H1846Z", 'fill="#3a3a3d" opacity=".5"'), path("M108 505H196L134 562Q108 552 108 528Z", 'fill="#19191c" opacity=".85"'), path("M1948 505H1866L1920 562Q1948 552 1948 528Z", 'fill="#19191c" opacity=".85"')]
    return "".join(o)

def face():
    x0, y0, x1, y1 = HOLE; cx, cy = KNOB
    seam, thin = 'fill="none" stroke="#060607" stroke-width="5"', 'fill="none" stroke="#d6d6d9" stroke-width="1.500"'
    o = [rect(5, 4, 2053, 636, 44, 'fill="url(#frame)"'), rect(7, 6, 2051, 634, 42, 'fill="none" stroke="url(#rim)" stroke-width="1.600" opacity=".55"'),
         rect(x0 - 1, y0 - 1, x1 + 1.500, y1 + 1.500, 51, 'fill="none" stroke="#a9a9ad" stroke-width="2" opacity=".5"'), rect(x0, y0, x1, y1, 50, 'fill="url(#well)"'), rect(x0 + 10, y0 + 9, x1 - 10, y1 - 12, 42, 'fill="none" stroke="#000" stroke-width="5" opacity=".7"'),
         path("M128 575H1928", 'fill="none" stroke="#77777b" stroke-width="1.300" opacity=".7"'), path(FACE, 'fill="#0c0c0d" stroke="#000" stroke-width="4"'),
         '<g clip-path="url(#body)">', carbon(),
         path(SLOT, 'fill="url(#lintel)"'), path("M300 108H1756L1712 156Q1684 181 1640 182H430Q392 181 364 160Z", 'fill="#0e0e0f"'), path("M352 180.500H1700", 'fill="none" stroke="#39393c" stroke-width="1.300"'),
         path(SRC, 'fill="url(#arm)"'), path(MODE, 'fill="url(#armLow)"'), path(NEXT, 'fill="url(#arm)"'), path("M1536 192L1626 286L1656 292L1716 264H1734L1800 198H1536Z", 'fill="url(#side)" opacity=".8"'), path(PREV, 'fill="url(#armLow)"'),
         path("M1626 288V352L1660 345V292Z", 'fill="#1b1b1e"'), path(IR, 'fill="url(#ir)"'), path(ROW, 'fill="url(#row)"')]
    # the seams between the parts, with the light along them
    o += [path("M136 72L297 222M136 566L284 428M1922 72L1734 264M1744 378L1922 566", seam), path("M133 75L294 225M1925 75L1738 266M133 563L281 427M1741 379L1919 565", thin + ' opacity=".55"'),
          path("M257 72L346 160Q382 191.500 430 191.500H1628Q1680 190 1710 160L1794 74", 'fill="none" stroke="#050506" stroke-width="5"'), path("M257 72L346 160Q382 191.500 430 191.500H524M536 191.500H1628Q1680 190.500 1710 160L1790 78", thin),
          path("M262 566L318 505Q360 460 424 457.500H500M1558 457.500H1640Q1702 462 1738 496L1800 566", thin + ' opacity=".5"')]
    # the display's window, half of it mirroring the sky
    o += [path(GLASS, 'fill="url(#ground)" stroke="#060607" stroke-width="5"'), '<g clip-path="url(#glass)">', rect(470, 190, 1640, 317.500, 0, 'fill="url(#sky)"'), rect(570, 240, 1482, 408, 14, 'fill="#fff" opacity=".035"'), "</g>",
          path("M480 243L530 192.500M1534 192.500L1622 284Q1626 288 1626 294V346Q1626 352 1622 356L1526 454M542 454.500H1526", thin + ' opacity=".75"'), path("M480 243Q509 280 511 326Q512 368 489 403L500 414", thin + ' opacity=".6"'),
          path(LOGO, 'fill="url(#logo)" fill-rule="evenodd"'), ink(WHITE, label("CDX-G1200U", 1367.500, 1487, 229, 16.5), xplod())]
    o += [small_keys(), path(BASS, 'fill="#000" stroke="#000" stroke-width="9" stroke-linejoin="round"'), path(BASS, f'fill="url(#bass)" stroke="{RED}" stroke-width="4"'), ink("#1c0709", label("EXTRA BASS", 953.500, 1106.500, 500.500, 21, weight=1.4))]
    # PTY and the cover of the USB port
    for d in (PTY, COVER):
        o += [path(d, 'fill="#000" stroke="#000" stroke-width="8" filter="url(#b2)"'), path(d, f'fill="url(#{"key" if d == PTY else "cover"})"')]
    o += [path("M124 281H250V357H124Z", 'fill="#fff" opacity=".04"'), path("M121 273H250M124 282V360", thin + ' opacity=".5"'), path("M1664 306Q1668 298 1706 286Q1742 275 1776 273.500H1914", 'fill="none" stroke="#f1f1f3" stroke-width="3" opacity=".6" filter="url(#b1)"'), path("M1672 341Q1700 356 1760 358H1912Q1920 357 1920 350V286", 'fill="none" stroke="#a9a9ad" stroke-width="1.500" opacity=".45"')]
    # the release for the front, sunk in its corner
    o += [path("M130 108Q136 100 142 108L165 136Q170 146 160 146H136Q130 146 130 138Z", 'fill="#3f3f43" stroke="#0c0c0d" stroke-width="3"'), path("M133 110Q136 105 140 110L163 138", thin + ' opacity=".7"')]
    jx, jy = JACK
    o += [circle(jx, jy, 48, 'fill="#070708"'), path(f"M{jx - 38} {jy + 10}A40 40 0 0 1 {jx + 32} {jy - 23}", 'fill="none" stroke="#dcdce0" stroke-width="5" opacity=".75" filter="url(#b1)"'), circle(jx, jy, 27, f'fill="none" stroke="{RED}" stroke-width="13"'), circle(jx, jy, 19, 'fill="#0d0d0e"'),
          rect(432, 490, 458, 517, 5, 'fill="none" stroke="#0b0b0c" stroke-width="2.500"'), rect(433, 491.500, 459, 518.500, 5, 'fill="none" stroke="#6b6b6f" stroke-width="1" opacity=".6"'), ink("#0d0d0e", label("IR", 438, 453, 511, 14, weight=1.4)),
          rect(148, 435, 185, 463, 4, 'fill="#1a1a1c" opacity=".8" stroke="#5a5a5e" stroke-width="1"'), rect(1850, 408, 1923, 463, 5, 'fill="#26262a" opacity=".6" stroke="#5a5a5e" stroke-width="1"')]
    # words that are only pressed into the plastic
    for s, a, b, y, cap in (("OFF", 260, 302, 146.500, 18.5), ("MODE", 238.500, 302, 511, 18.5), ("SCRL", 1860, 1919, 432, 19)):
        o += [f'<g transform="translate(1 1.500)">{ink("#86868a", label(s, a, b, y, cap))}</g>', ink("#29292c" if s != "OFF" else "#1d1d20", label(s, a, b, y, cap, weight=1))]
    o += [rect(232, 132, 253, 142, 5, 'fill="#4b4b4f" stroke="#1a1a1c" stroke-width="1.500"'), rect(1835, 417, 1855, 427, 5, 'fill="#4b4b4f" stroke="#1a1a1c" stroke-width="1.500"')]
    o += [lines("#000", 5), lines(RED), ink(RED, red_prints()), ink(GREY, grey_prints())]
    # the knob's well; the knob itself turns
    o += [circle(cx, cy + 5, 146, 'fill="#000" opacity=".6" filter="url(#b4)"'), circle(cx, cy, 139, 'fill="url(#collar)"'), circle(cx, cy, 138, 'fill="none" stroke="#55555a" stroke-width="1.500" opacity=".7"'), "</g>"]
    return placed("".join(o))

def lights():
    red = ink(HOT, red_prints())
    x, y = JACK
    ring = circle(x, y, 27, f'fill="none" stroke="#ff6470" stroke-width="13"') + circle(x, y, 33, f'fill="none" stroke="{HOT}" stroke-width="2"') + circle(x, y, 21, f'fill="none" stroke="{HOT}" stroke-width="2"')
    bass = path(BASS, f'fill="url(#bassOn)" stroke="{HOT}" stroke-width="4"')
    return placed(f'<g clip-path="url(#body)"><g filter="url(#b4)" opacity=".5">{lines(HOT, 3)}{red}{ring}{bass}</g>' + lines(HOT) + red + ring + bass + ink("#260508", label("EXTRA BASS", 953.500, 1106.500, 500.500, 21, weight=1.4)) + ink(WHITE, grey_prints()) + "</g>")

def key_shapes():
    """The keys' own outlines; the knob covers what lies under it."""
    keys = [LEFT_TOP, LEFT_LOW, PTY, COVER, SRC, MODE, NEXT, PREV, RIGHT_TOP, RIGHT_LOW, BASS] + [slab(n) for n in range(6)]
    return placed("".join(path(k) for k in keys) + circle(*JACK, 34))

# The parts of the carbon that are keys of their own.
LEFT_TOP = "M130 108Q136 100 142 108L165 136Q170 146 160 146H136Q130 146 130 138Z"
LEFT_LOW = "M148 435H185V463H148Z"
RIGHT_TOP = "M1896 110H1935V146H1896Z"
RIGHT_LOW = "M1850 408H1923V463H1850Z"

def knob_shape(): return placed(circle(*KNOB, 140))

LCD = {
    "note": path("M-14 11.500V-13H11V11", 'fill="none" stroke-width="3"') + rect(-14, -13, 11, -8) + '<ellipse cx="-18" cy="12" rx="5" ry="4"/><ellipse cx="7" cy="12" rx="5" ry="4"/>',
    "eq": label("EQ", -22, 22, 10, 20, "b", weight=2.5, slant=.2), "loop": loop(0, 0, 1),
    "cd": circle(0, 0, 13.5, 'fill="none" stroke-width="2.600"') + circle(0, 0, 3.5, 'fill="none" stroke-width="2"') + path("M-3 -4L-9 -9A13 13 0 0 1 0 -13V-5ZM3 4L9 9A13 13 0 0 1 0 13V5Z"),
}
