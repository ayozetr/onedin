"""The chrome faceplate itself, traced over its studio photograph. Units: a 1848x562 grid."""
from silver_face import blur, chevron, grad, path, text

W, H = 1848, 562

def ellipse(cx, cy, rx, ry): return f"M{cx - rx} {cy}A{rx} {ry} 0 1 1 {cx + rx} {cy}A{rx} {ry} 0 1 1 {cx - rx} {cy}Z"

# The parts that the light shows through, or that are pressed.
GLASS = "M546 157H1481Q1478 215 1479 285Q1480 350 1475 407H549Q543 340 542 285Q542 215 546 157Z"
LEFT = "M233 133Q276 190 273 285Q270 365 238 409Q180 405 150 360Q128 320 130 272Q134 215 165 172Q196 142 233 138Z"
UP = "M255 145Q330 142 384 212L300 262L291 258Q284 190 255 145Z"
DOWN = "M292 292L320 318L394 331Q372 372 330 392Q300 404 264 404Q286 370 292 292Z"
BLADE = "M234 120L250 121Q282 180 290 254L299 266V284L290 296Q286 370 257 425L236 426Q272 370 273 285Q274 190 234 120Z"
TRACK = ellipse(397, 272, 97, 47)
TRACK_IN = ellipse(396, 273, 80, 36)
MENU = "M125 279Q127 249 160 249Q196 252 203 278Q198 304 162 306Q127 306 125 279Z"
SOURCE = "M1584 291Q1586 263 1616 263Q1668 266 1677 291Q1668 322 1614 323Q1586 320 1584 291Z"
DIM = "M1631 172H1682Q1695 172 1700 184Q1716 230 1717 284Q1717 345 1705 385Q1700 398 1684 399H1630Q1617 350 1616 324Q1672 320 1680 291Q1670 262 1621 258Q1622 215 1631 172Z"
OPEN = ellipse(1716, 104, 25, 27)
PILLS = {"band": (469, 141, 36, 17), "mute": (470, 408, 36, 18), "disp": (1555, 139, 36, 17), "hdb": (1555, 404, 36, 17)}

DEFS = "".join([
    grad("metal", [(0, "#ffffff"), (.1, "#e9eaed"), (.2, "#b9bbc1"), (.45, "#a4a6ae"), (.75, "#a0a2aa"), (.86, "#b4b6bb"), (1, "#f4f4f7")], 0, 56, 0, 450, True),
    grad("brow", [(0, "#ffffff"), (.6, "#eeeff2"), (1, "#dcdee3")], 0, 56, 0, 108, True),
    grad("browShade", [(0, "#70727c", .9), (.45, "#83858f", .5), (1, "#9a9ca4", 0)], 0, 100, 0, 156, True),
    grad("side", [(0, "#868e94"), (.2, "#848c92"), (.205, "#d3d6e2"), (.4, "#c3c7d2"), (.52, "#a9adb4"), (.6, "#6a6d70"), (.7, "#2a2b2d"), (.8, "#0e0f11"), (1, "#0b0c0e")], 0, 60, 0, 452, True),
    grad("lip", [(0, "#7c838a"), (.8, "#6b7278"), (1, "#7d848a")]),
    grad("shelf", [(0, "#3a3d45"), (1, "#24262b")]),
    grad("bowl", [(0, "#ffffff"), (.2, "#f3f3f6"), (.45, "#b7b9bf"), (.7, "#8e9096"), (1, "#a9abb1")], 200, 125, 330, 420, True),
    grad("grey", [(0, "#77777d"), (.45, "#8d8d93"), (.62, "#adadb3"), (1, "#c9c8ce")], 0, 135, 0, 410, True),
    grad("darkGrey", [(0, "#7b7a7f"), (1, "#69686d")]),
    grad("lightGrey", [(0, "#dfdee3"), (1, "#d5d4da")]),
    grad("chrome", [(0, "#ffffff"), (.28, "#e4e3e2"), (.5, "#8f8a82"), (.72, "#6d6860"), (1, "#c9c4ba")]),
    grad("gold", [(0, "#7c766b"), (.4, "#9f988b"), (.5, "#b3ac9f"), (.75, "#ddd8cd"), (1, "#f1eee6")]),
    grad("pearl", [(0, "#ffffff"), (.42, "#f6f4f0"), (.62, "#b9b2a5"), (.85, "#90897c"), (1, "#a8a294")]),
    grad("pill", [(0, "#ffffff"), (.4, "#eeeff0"), (.62, "#a9abb0"), (1, "#8c8e93")]),
    grad("ball", [(0, "#8f9297"), (.25, "#ffffff"), (.55, "#d5d7da"), (.75, "#7a7d82"), (1, "#34363a")]),
    grad("bladeOff", [(0, "#0d2f4c"), (.5, "#12395f"), (1, "#0d2f4c")]),
    grad("bladeOn", [(0, "#0a5fae"), (.5, "#1b8bee"), (1, "#0a5fae")]),
    grad("well", [(0, "#55586b"), (.15, "#8688a0"), (.8, "#9a9cb0"), (1, "#7b7d90")], 0, 140, 0, 412, True),
    grad("sill", [(0, "#9c9da6"), (.25, "#c4c5cc"), (.6, "#f6f6fa"), (1, "#e4e4ea")], 0, 408, 0, 446, True),
    grad("orange", [(0, "#f6b469"), (1, "#d98a3c")]),
    blur("b1", 1), blur("b2", 2.2), blur("b4", 4.5), blur("b9", 10),
])

SPLIT_LEFT = "M193 57Q216 82 236 119"
SHELL = "M80 100Q80 57 118 57H1722Q1760 57 1761 100Q1766 280 1761 452Q1758 490 1725 490H1652H192H112Q82 490 80 460Z"
LETTERS = "#1f7fc4"

def words(colour):
    """What is printed on the keys, which the light shows through."""
    t = lambda s, a, b, y, cap, **k: path(text(s, a, b, y, cap, "b", slant=.2, **k))
    o = [t("VOL", 195, 235, 218, 15), t("DISC", 300, 347, 205, 15), t("DISC", 301, 351, 356, 15), t("MENU", 136, 190, 285, 15),
         t("TUNE", 371, 425, 270, 14), t("TRACK", 369, 425, 296, 14), t("BAND", 449, 490, 147, 11.5), t("MUTE", 450, 490, 414, 11.5),
         t("DISP", 1539, 1574, 145, 11.5), t("HDB", 1541, 1572, 410, 11.5), t("SOURCE", 1598, 1660, 298, 14.5), t("DIM", 1641, 1682, 226, 15), t("DIM", 1641, 1682, 376, 15),
         path("M358 283L347 288.500L356 294ZM367 283L356 288.500L365 294Z" "M431 283L440 288.500L429 294ZM440 283L449 288.500L438 294Z")]
    lines = [chevron(p, 2.800) for p in ([(210, 196), (221, 185), (232, 196)], [(209, 353), (221, 364), (233, 353)], [(312, 184), (323, 174), (334, 184)], [(313, 364), (325, 375), (338, 364)],
                                          [(361, 258), (350, 264), (360, 270)], [(436, 258), (448, 264), (435, 270)])]
    return f'<g fill="{colour}">{"".join(o)}</g><g stroke="{colour}">{"".join(lines)}</g>'

def pill(cx, cy, rx, ry):
    return path(ellipse(cx, cy + 4, rx + 4, ry + 5), 'fill="#3f4148" opacity=".55" filter="url(#b2)"') + path(ellipse(cx, cy + 1.500, rx + 3, ry + 3.500), 'fill="#f3f3f6" opacity=".8"') \
        + path(ellipse(cx, cy, rx + 1.500, ry + 1.500), 'fill="#1b1c20"') + path(ellipse(cx, cy, rx - 1.500, ry - 1.500), 'fill="url(#pill)"') + path(ellipse(cx, cy - ry * .42, rx * .7, ry * .3), 'fill="#fff" opacity=".85" filter="url(#b1)"')

def logo():
    plate = "M812 69H842Q853 70 856 79H997L999 70H1016L1015 79H1024Q1037 82 1037 91Q1036 102 1024 103H809V72Z"
    d = text("Panasonic", 814, 1032, 98, 26, "b")
    return path(plate, 'fill="#1d1d20" stroke="#1d1d20" stroke-width="2" stroke-linejoin="round"') + path(d, 'fill="#fdfdfd" stroke="#fdfdfd" stroke-width=".9"')

def disc_logo():
    strokes = "M112 77V101H103Q100 101 100 98V88Q100 85 103 85H111M121 85V101M142 85H132Q129.500 85 129.500 87.500V90.500Q129.500 93 132 93H139Q141.500 93 141.500 95.500V98.500Q141.500 101 139 101H129M161 90V88Q161 85 158 85H152Q149.500 85 149.500 88V98Q149.500 101 152 101H158Q161 101 161 98V96"
    o = f'<g fill="none" stroke-linecap="square">' + path(strokes, 'stroke="#d9a26c" stroke-width="6.400"') + path(strokes, 'stroke="#7f868c" stroke-width="3.800"') + "</g>"
    return o + path(text("COMPACT", 117, 164, 80, 5.2, "b"), 'fill="#d9a26c"') + path(text("DIGITAL AUDIO", 97, 164, 112, 5.4, "b"), 'fill="#d9a26c"')

def face():
    """Everything with the power off, without the outer frame."""
    ink = "#17181b"
    o = ['<rect x="58" y="34" width="1732" height="492" fill="#08080a"/>', path("M90 496H1750V506H90Z", 'fill="#1c1d24"'),
         path(SHELL, 'fill="#5d6166" stroke="#b9bdc2" stroke-width="2"'), f'<clipPath id="shell">{path(SHELL)}</clipPath><g clip-path="url(#shell)">',
         # the ends, dark chrome
         '<rect x="70" y="50" width="1700" height="404" fill="url(#side)"/>',
         path("M84 452V100Q84 62 118 61H196", 'fill="none" stroke="#fff" stroke-width="2.500" opacity=".75"'), path("M1680 61H1722Q1755 62 1757 100V452", 'fill="none" stroke="#fff" stroke-width="2.500" opacity=".75"'),
         # the lip along the bottom
         '<rect x="70" y="452" width="1700" height="40" fill="url(#lip)"/><path d="M80 452.500H1762" stroke="#d3d5d8" stroke-width="2.500"/><path d="M80 456H1762" stroke="#17181b" stroke-width="3"/>',
         # the middle
         '<clipPath id="middle"><path d="M193 57H1678Q1636 130 1628 175Q1614 250 1616 300Q1620 380 1638 451H222Q262 400 272 340Q282 200 236 119Q216 82 193 57Z"/></clipPath><g clip-path="url(#middle)">',
         '<rect x="180" y="50" width="1520" height="404" fill="url(#metal)"/>',
         path("M205 66Q420 78 560 98Q800 112 920 111Q1100 108 1280 92Q1500 64 1672 64V160H205Z", 'fill="url(#browShade)"'),
         path("M193 56H1690V62Q1500 62 1280 90Q1100 107 920 108Q760 107 560 95Q400 74 205 64Z", 'fill="url(#brow)"'), path("M205 65Q400 75 560 96Q760 108 920 109Q1100 108 1280 91Q1500 63 1672 63", 'fill="none" stroke="#5a5c68" stroke-width="2.200"'),
         # soft dishes pressed into the metal around the two groups of keys
         path("M400 150Q470 190 498 260Q506 330 440 420", 'fill="none" stroke="#fff" stroke-width="9" opacity=".55" filter="url(#b2)"'), path("M1625 178Q1565 210 1556 280Q1558 330 1580 360", 'fill="none" stroke="#fff" stroke-width="7" opacity=".5" filter="url(#b2)"'),
         path("M470 250Q470 360 330 430H500V250Z", 'fill="#6f717a" opacity=".25" filter="url(#b9)"'),
         '<circle cx="390" cy="122" r="32" fill="#92959b" opacity=".75" filter="url(#b1)"/>',
         path("M230 451Q330 440 420 424Q500 409 548 411H1484Q1500 411 1522 424Q1580 440 1640 440V452H222Z", 'fill="url(#sill)"'), "</g>",
         path(SPLIT_LEFT, 'fill="none" stroke="#1b1c20" stroke-width="2.500"'), path("M196 57Q219 82 239 119", 'fill="none" stroke="#fff" stroke-width="1.500" opacity=".6"'), path("M1678 57Q1636 130 1628 175M1622 330Q1624 390 1638 451L1652 490M222 451L192 490", 'fill="none" stroke="#1b1c20" stroke-width="2.500"'), "</g>"]
    # prints
    bold = lambda s, a, b, y, cap: path(text(s, a, b, y, cap, slant=.2), f'fill="{ink}" stroke="{ink}" stroke-width=".4"')
    orange = lambda s, a, b, y, cap, f: path(text(s, a, b, y, cap, f), 'fill="#5a3a18" opacity=".55" transform="translate(1 1.200)"') + path(text(s, a, b, y, cap, f), 'fill="url(#orange)"')
    o += [logo(), disc_logo(), bold("CQ - DF801U", 1068, 1207, 96, 15.5), bold("SET/APM", 436, 501, 117, 11.5), bold("CH·C", 491, 523, 178, 11), bold("PWR", 1558, 1600, 250, 13), bold("S-HDB", 1510, 1558, 378, 13),
          f'<rect x="491" y="184" width="15" height="18" fill="{ink}"/><rect x="509" y="184" width="15" height="18" fill="{ink}"/>' + path(text("1", 495.500, 501, 198, 10, "b") + text("2", 512.500, 520.500, 198, 10, "b"), 'fill="#c9cad0"'),
          path("M518 130H523V141H518ZM526 130H531V141H526ZM534 141L540 130H541.500L535.500 141ZM543 129.500L556 135.500L543 141.500Z", f'fill="{ink}"'),
          path(text("REMOTE", 358, 427, 106, 12, slant=.2), 'fill="#fff" opacity=".9" transform="translate(1 1.200)"') + path(text("REMOTE", 358, 427, 106, 12, slant=.2), 'fill="#7d7f86"'),
          orange("MOSFET", 1252, 1343, 132, 15, "s"), orange("60Wx4", 1356, 1489, 134, 28, "s"),
          path(text("CD RECEIVER WITH FULL DOT MATRIX DISPLAY", 778, 1236, 428, 11.5, slant=.2), 'fill="#dc9350"')]
    # the display's well
    o += [path("M528 141Q700 148 1012 148Q1330 148 1496 141Q1489 220 1492 290Q1494 360 1486 415H538Q530 350 528 290Q526 210 528 141Z", 'fill="url(#well)"'), path("M538 413H1486", 'fill="none" stroke="#fff" stroke-width="4"'),
          path("M1490 146Q1486 220 1489 290Q1491 360 1484 412M533 146Q529 220 532 290Q534 360 541 412", 'fill="none" stroke="#c9cad6" stroke-width="2.500" opacity=".8"'), path(GLASS, 'fill="#04060f" stroke="#1b1d2c" stroke-width="3"')]
    # the round control: its bowl, the four keys and the blade between them
    ring = "M236 113Q160 118 124 200Q92 290 128 362Q166 430 236 432"
    o += [path(ring, 'fill="none" stroke="#1a1b1e" stroke-width="11"'), path(ring, 'fill="none" stroke="#7d8086" stroke-width="7"'), path("M123 206Q98 290 126 356Q164 426 236 430", 'fill="none" stroke="#fff" stroke-width="2" opacity=".8"'),
          '<circle cx="274" cy="272" r="153" fill="#101114"/><circle cx="274" cy="272" r="149" fill="url(#bowl)"/>', path("M126 240H112V318H126Z", 'fill="#cfd0d4" stroke="#2a2b2f" stroke-width="1.500"')]
    o += [f'<clipPath id="bowlClip"><circle cx="274" cy="272" r="149"/></clipPath><g clip-path="url(#bowlClip)">',
          path(LEFT, 'fill="url(#grey)"'),
          path(UP, 'fill="url(#darkGrey)"'), path(DOWN, 'fill="url(#lightGrey)"'), "</g>",
          path("M233 133Q276 190 273 285Q270 365 238 409", 'fill="none" stroke="#fff" stroke-width="1.500" opacity=".7"'),
          path(BLADE, 'fill="#070d16" stroke="#070d16" stroke-width="3" stroke-linejoin="round"'), path(BLADE, 'fill="url(#bladeOff)"'),
          # MENU
          path("M126 241Q210 228 228 268Q238 292 216 310Q190 322 134 320Z", 'fill="#f1f1f4" opacity=".65" filter="url(#b2)"'), path("M126 250Q132 240 162 240Q206 244 213 278Q206 314 162 317Q134 317 128 308Z", 'fill="#0c0c0e"'), path(MENU, 'fill="url(#pearl)"'), path(ellipse(160, 259, 26, 7), 'fill="#fff" opacity=".9" filter="url(#b1)"'),
          # TUNE/TRACK
          path(ellipse(399, 280, 100, 50), 'fill="#2c2d33" opacity=".55" filter="url(#b4)"'), path(ellipse(397, 270, 101, 53), 'fill="#e9e9ec"'), path(ellipse(397, 272, 100, 50.500), 'fill="#141416"'), path(TRACK, 'fill="url(#chrome)"'),
          path("M306 258Q340 229 397 228Q454 229 488 258Q450 236 397 236Q344 236 306 258Z", 'fill="#fff" filter="url(#b1)"'), path(TRACK_IN, 'fill="url(#gold)" stroke="#6d675c" stroke-width="1.500"')]
    # the dimmer and SOURCE
    o += [path("M1629 162H1684Q1704 162 1711 180Q1727 230 1728 285Q1727 350 1714 390Q1707 411 1686 412H1630", 'fill="none" stroke="#fff" stroke-width="5" opacity=".85"'), path("M1629 165H1684Q1702 166 1708 182Q1723 230 1724 285Q1724 345 1711 388Q1705 408 1686 409H1628Q1614 350 1613 300Q1613 230 1629 165Z", 'fill="#17181b"'),
          '<clipPath id="dimClip"><path d="M1631 172H1682Q1695 172 1700 184Q1716 230 1717 284Q1717 345 1705 385Q1700 398 1684 399H1630Q1616 350 1616 300Q1616 230 1631 172Z"/></clipPath><g clip-path="url(#dimClip)"><rect x="1610" y="170" width="112" height="116" fill="url(#darkGrey)"/><rect x="1610" y="284" width="112" height="118" fill="url(#lightGrey)"/>',
          '<rect x="1610" y="262" width="112" height="60" fill="#a5a4aa" filter="url(#b9)"/><rect x="1625" y="172" width="70" height="7" fill="#fff" filter="url(#b1)"/>', path("M1620 246Q1690 252 1692 291Q1688 338 1618 342", 'fill="none" stroke="#fff" stroke-width="9" opacity=".7" filter="url(#b2)"'), "</g>",
          path("M1579 292Q1582 258 1616 258Q1674 262 1683 291Q1674 327 1614 328Q1582 325 1579 292Z", 'fill="#0f0f11"'), path(SOURCE, 'fill="url(#pearl)"'), path(ellipse(1624, 273, 30, 6.500), 'fill="#fff" opacity=".9" filter="url(#b1)"')]
    o += [pill(*p) for p in PILLS.values()]
    o += [path(ellipse(1716, 104, 28.500, 30.500), 'fill="#1b1c20"'), path(OPEN, 'fill="url(#ball)"'), path(ellipse(1714, 90, 14, 7), 'fill="#fff" opacity=".8" filter="url(#b1)"'), path(text("OPEN", 1697, 1736, 110, 11, slant=.2), 'fill="#3f4247"')]
    return "".join(o) + words("#2f6d9f")

def lights():
    """What the power adds, to be laid over `face`."""
    return path(GLASS, 'fill="#0b4bd0" filter="url(#b9)" opacity=".28"') + path(BLADE, 'fill="#1b8bee" filter="url(#b4)" opacity=".75"') + path(BLADE, 'fill="url(#bladeOn)"') + path("M246 128Q282 190 283 276Q282 360 250 420", 'fill="none" stroke="#8fd0ff" stroke-width="2.500" filter="url(#b1)" opacity=".8"') \
        + f'<g filter="url(#b2)" opacity=".55">{words("#2f9cf5")}</g>' + words("#0f86e6")

def key_shapes():
    """The outlines of the keys, to light the pressed one. Those that lie on others, and DISC, are apart."""
    holes = path(ellipse(397, 272, 101, 53), 'fill="#000"') + path("M120 238H165Q214 244 215 278Q206 316 162 319H120Z", 'fill="#000"') + path("M1575 292Q1582 256 1616 256Q1676 260 1685 291Q1676 329 1614 330Q1580 327 1575 292Z", 'fill="#000"')
    mask = f'<mask id="holes"><rect width="{W}" height="{H}" fill="#fff"/>{holes}</mask>'
    small = [path(ellipse(cx, cy, rx - 1.500, ry - 1.500)) for cx, cy, rx, ry in PILLS.values()]
    return mask + '<g mask="url(#holes)">' + "".join(map(path, (LEFT, DIM))) + "</g>" + "".join(small) + path(OPEN), path(TRACK) + path(MENU) + path(SOURCE), mask + '<g mask="url(#holes)">' + path(UP) + path(DOWN) + "</g>"
