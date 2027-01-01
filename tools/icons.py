#!/usr/bin/env python3
"""Builds the two fonts the app carries for systems without Windows' own.

  assets/fonts/Icons.ttf  the symbols the app draws, under the codes of Segoe Fluent Icons
  assets/fonts/Marks.ttf  the few marks written inside text that the text fonts do not have

The shapes are Microsoft's Fluent UI System Icons (MIT, assets/fonts/Icons-LICENSE.txt), and a few
drawn here where Fluent has no match. Each one sits at the size and place of the same symbol in
Windows' font, so the drawing code is the same everywhere. Only Windows' measures are read, never
its shapes.

For a new symbol: add a line to ICONS and run this on Windows (needs fontTools).

  python tools/icons.py FOLDER     FOLDER holds FluentSystemIcons-{Regular,Filled}.{ttf,json}, from
                                   github.com/microsoft/fluentui-system-icons/tree/main/fonts
"""
import json
import os
import re
import sys
from math import cos, pi, radians, sin

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from fontTools.ttLib.tables._g_l_y_f import flagOverlapSimple

# Segoe's code: the Fluent symbol's name; a trailing * takes the filled one, a leading = is drawn here
ICONS = {
    0xE70D: "chevron_down", 0xE70E: "chevron_up", 0xE70F: "edit", 0xE711: "dismiss", 0xE71B: "link",
    0xE720: "mic", 0xE72A: "arrow_right", 0xE72B: "arrow_left", 0xE72C: "arrow_clockwise", 0xE734: "star",
    0xE735: "star*", 0xE73E: "checkmark", 0xE740: "arrow_maximize", 0xE74D: "delete", 0xE74E: "save",
    0xE751: "arrow_enter_left", 0xE765: "keyboard", 0xE767: "=speaker", 0xE768: "play", 0xE769: "pause",
    0xE76C: "chevron_right", 0xE774: "globe", 0xE77F: "clipboard_paste", 0xE7A7: "arrow_undo",
    0xE7B8: "archive", 0xE7BA: "warning", 0xE7C9: "=touch", 0xE7E8: "power", 0xE81C: "history",
    0xE896: "arrow_download", 0xE8A7: "open", 0xE8AB: "arrow_swap", 0xE8AC: "rename_a", 0xE8B7: "folder",
    0xE8BB: "dismiss", 0xE8BD: "chat", 0xE8C8: "copy", 0xE8D2: "text_font", 0xE8E4: "text_align_left",
    0xE8EF: "calculator", 0xE90E: "panel_bottom", 0xE915: "circle_small*", 0xE921: "subtract", 0xE946: "info",
    0xE950: "=chip", 0xEB52: "heart*", 0xF2B7: "local_language_globe",
}
# written inside text: "Right Ctrl + →", the key marks of the spoken commands
MARKS = {0x2190: "=left", 0x2192: "=right", 0x21B5: "arrow_enter_left", 0x232B: "backspace"}

SEGOE = r"C:\Windows\Fonts\SegoeIcons.ttf"
SEGOE_TEXT = r"C:\Windows\Fonts\seguisym.ttf"
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "fonts")
LINE = 128  # the weight of Segoe's icon lines, in a 2048 em
SOURCE_EM = 500  # Fluent's em
SOURCES = {}


def bounds(glyphs, name):
    pen = BoundsPen(glyphs)
    glyphs[name].draw(pen)
    return pen.bounds


def place(pen, icon, box):
    """A Fluent symbol, at the size and place of `box`, its lines no thinner than Windows'."""
    style = "filled" if icon.endswith("*") else "regular"
    names, codes, shapes = SOURCES[style]
    pattern = re.compile(rf"ic_fluent_{icon.rstrip('*')}_(\d+)_{style}")
    sizes = {int(m.group(1)): value for key, value in names.items() if (m := pattern.fullmatch(key))}
    if not sizes:
        sys.exit(f"no Fluent symbol called {icon}")
    # the 20 px drawing has Segoe's line weight; the nearest one otherwise
    drawn_at = min(sizes, key=lambda s: abs(s - 20))
    shape = codes[sizes[drawn_at]]
    x0, y0, x1, y1 = box
    a0, b0, a1, b1 = bounds(shapes, shape)
    size, source = max(x1 - x0, y1 - y0), max(a1 - a0, b1 - b0)
    # a symbol made small has thin lines: it is drawn a little smaller and then thickened, by
    # laying copies of it a step apart in eight directions
    k, step = size / source, 0
    thin = SOURCE_EM / drawn_at  # one pixel of the drawing
    if style == "regular" and thin * k < LINE:
        k = (size - LINE) / (source - thin)
        step = (LINE - thin * k) / 2
    recorded = DecomposingRecordingPen(shapes)
    shapes[shape].draw(recorded)
    middle = (x0 + x1 - k * (a0 + a1)) / 2, (y0 + y1 - k * (b0 + b1)) / 2
    around = [(step * cos(i * pi / 4), step * sin(i * pi / 4)) for i in range(8)] if step else []
    for dx, dy in [(0, 0)] + around:
        recorded.replay(TransformPen(pen, (k, 0, 0, k, middle[0] + dx, middle[1] + dy)))


def polygon(pen, points):
    points = [(round(x), round(y)) for x, y in points]
    pen.moveTo(points[0])
    for point in points[1:]:
        pen.lineTo(point)
    pen.closePath()


def rounded(pen, x0, y0, x1, y1, r, hole=False):
    """A rounded rectangle: clockwise is filled, the other way round cuts a hole."""
    # clockwise: each side's end, the corner it bends round, and where it comes out
    sides = [((x0, y1 - r), (x0, y1), (x0 + r, y1)), ((x1 - r, y1), (x1, y1), (x1, y1 - r)),
             ((x1, y0 + r), (x1, y0), (x1 - r, y0)), ((x0 + r, y0), (x0, y0), (x0, y0 + r))]
    pen.moveTo(sides[-1][2])
    if hole:  # the same outline walked backwards
        for i in range(3, -1, -1):
            end, corner, _ = sides[i]
            pen.qCurveTo(corner, end)
            pen.lineTo(sides[i - 1][2])
    else:
        for end, corner, out in sides:
            pen.lineTo(end)
            pen.qCurveTo(corner, out)
    pen.closePath()


def chip(pen, box):
    """A processor: a square outline with four pins a side."""
    x0, y0, x1, y1 = box
    wide = x1 - x0
    pin, r = 0.17 * wide, 0.11 * wide
    rounded(pen, x0 + pin, y0 + pin, x1 - pin, y1 - pin, r)
    rounded(pen, x0 + pin + LINE, y0 + pin + LINE, x1 - pin - LINE, y1 - pin - LINE, max(r - LINE, 24), hole=True)
    half = LINE * 0.4
    for i in range(4):
        at = pin + r * 0.5 + (wide - 2 * pin - r) * i / 3
        x, y = x0 + at, y0 + at
        rounded(pen, x - half, y1 - pin - LINE / 2, x + half, y1, half)
        rounded(pen, x - half, y0, x + half, y0 + pin + LINE / 2, half)
        rounded(pen, x0, y - half, x0 + pin + LINE / 2, y + half, half)
        rounded(pen, x1 - pin - LINE / 2, y - half, x1, y + half, half)


def touch(pen, box):
    """A pointer and a hand: by mouse or by finger."""
    x0, y0, x1, y1 = box
    wide, high = x1 - x0, y1 - y0
    place(pen, "cursor", (x0, y0 + 0.24 * high, x0 + 0.62 * wide, y1))
    place(pen, "hand_point", (x0 + 0.40 * wide, y0, x1, y0 + 0.70 * high))


def arrow(pen, box, left):
    """The arrow written between two words, thin as the text around it."""
    x0, y0, x1, y1 = box
    mid, half, t = (y0 + y1) / 2, (y1 - y0) / 2, 140
    w = t * 2 ** 0.5
    points = [(x0, mid + t / 2), (x1 - w - t / 2, mid + t / 2), (x1 - w - half, y1), (x1 - half, y1), (x1, mid),
              (x1 - half, y0), (x1 - w - half, y0), (x1 - w - t / 2, mid - t / 2), (x0, mid - t / 2)]
    if left:  # mirrored, and back to front so it still runs clockwise
        points = [(x0 + x1 - x, y) for x, y in reversed(points)]
    polygon(pen, points)


def arc(pen, cx, cy, r, half, thick):
    """A thick arc with round ends, `half` degrees above and below its middle on the right."""
    half, h = radians(half), thick / 2

    def at(x, y, radius, angle):
        return x + radius * cos(angle), y + radius * sin(angle)

    def sweep(x, y, radius, start, end, steps):
        return [at(x, y, radius, start + (end - start) * i / steps) for i in range(steps + 1)]

    top, low = at(cx, cy, r, half), at(cx, cy, r, -half)
    # clockwise all round: down the outside, round the lower end, up the inside, round the upper
    polygon(pen, sweep(cx, cy, r + h, half, -half, 24) + sweep(*low, h, -half, -half - pi, 8)[1:]
            + sweep(cx, cy, r - h, -half, half, 24)[1:] + sweep(*top, h, half + pi, half, 8)[1:-1])


def speaker(pen, box):
    """A loudspeaker with three waves, where Fluent's has two; measured from Windows' symbol."""
    x0, y0, x1, y1 = box
    u, mid = (x1 - x0) / 2048, (y0 + y1) / 2  # Windows' symbol is as wide as its em
    place(pen, "speaker_0", (x0, mid - 722 * u, x0 + 896 * u, mid + 722 * u))
    for cx, r, half in ((704, 512, 39.3), (834, 766, 47.9), (961, 1023, 51.4)):
        arc(pen, x0 + cx * u, mid, r * u, half, LINE * u)


DRAWN = {"chip": chip, "touch": touch, "speaker": speaker, "left": lambda p, b: arrow(p, b, True), "right": lambda p, b: arrow(p, b, False)}


def build(file, family, table, measures, every_weight=False):
    theirs_font = TTFont(measures)
    wanted, theirs, hhea = theirs_font.getBestCmap(), theirs_font.getGlyphSet(), theirs_font["hhea"]
    order, cmap, glyphs, advances = [".notdef"], {}, {".notdef": TTGlyphPen(None).glyph()}, {".notdef": 0}
    for code, icon in sorted(table.items()):
        pen = TTGlyphPen(None)
        box = bounds(theirs, wanted[code])
        if icon.startswith("="):
            DRAWN[icon[1:]](pen, box)
        else:
            place(pen, icon, box)
        name = f"uni{code:04X}"
        order.append(name)
        cmap[code] = name
        glyphs[name] = pen.glyph()
        glyphs[name].flags[0] |= flagOverlapSimple  # thickened and drawn parts may overlap
        advances[name] = theirs_font["hmtx"][wanted[code]][0]

    made = FontBuilder(theirs_font["head"].unitsPerEm, isTTF=True)
    made.setupGlyphOrder(order)
    made.setupCharacterMap(cmap)
    made.setupGlyf(glyphs)
    glyf = made.font["glyf"]
    made.setupHorizontalMetrics({n: (advances[n], getattr(glyf[n], "xMin", 0)) for n in order})
    made.setupHorizontalHeader(ascent=hhea.ascent, descent=hhea.descent)
    # without a PostScript name the font database drops the font
    made.setupNameTable({"familyName": family, "styleName": "Regular", "psName": family.replace(" ", "") + "-Regular",
                         "copyright": "Fluent UI System Icons, (c) Microsoft Corporation, MIT License"})
    # The text library passes over a face whose weight is not the text's. A weight axis with the same
    # shapes along it makes one face answer to plain and bold text alike.
    if every_weight:
        made.setupFvar(axes=[("wght", 100, 400, 900, "Weight")], instances=[])
    made.setupOS2(sTypoAscender=hhea.ascent, sTypoDescender=hhea.descent, usWinAscent=hhea.ascent,
                  usWinDescent=max(-hhea.descent, 0), usWeightClass=400)
    made.setupPost()
    # the same input gives the same file
    made.font.recalcTimestamp = False
    made.font["head"].created = made.font["head"].modified = 0
    path = os.path.join(OUT, file)
    made.save(path)
    print(f"{file}: {len(cmap)} symbols, {os.path.getsize(path)} bytes")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    for style in ("Regular", "Filled"):
        base = os.path.join(sys.argv[1], f"FluentSystemIcons-{style}")
        font = TTFont(base + ".ttf")
        with open(base + ".json", encoding="utf-8") as f:
            SOURCES[style.lower()] = (json.load(f), font.getBestCmap(), font.getGlyphSet())
    build("Icons.ttf", "Dictagram Icons", ICONS, SEGOE)
    build("Marks.ttf", "Dictagram Marks", MARKS, SEGOE_TEXT, every_weight=True)


if __name__ == "__main__":
    main()
