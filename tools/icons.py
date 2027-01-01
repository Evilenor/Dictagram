#!/usr/bin/env python3
"""Builds assets/fonts/Icons.ttf: the symbols the app draws, for systems without Windows' icon font.

The shapes are Microsoft's Fluent UI System Icons (MIT, assets/fonts/Icons-LICENSE.txt). Each one
sits under the code that Segoe Fluent Icons uses for the same symbol, at Segoe's size and place, so
the drawing code is the same everywhere. Only Segoe's measures are read, never its shapes.

For a new symbol: add a line to ICONS and run this on Windows (needs fontTools).

  python tools/icons.py FOLDER     FOLDER holds FluentSystemIcons-{Regular,Filled}.{ttf,json}, from
                                   github.com/microsoft/fluentui-system-icons/tree/main/fonts
"""
import json
import os
import re
import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

# Segoe's code: the Fluent symbol's name; a trailing * takes the filled one
ICONS = {
    0xE70D: "chevron_down", 0xE70E: "chevron_up", 0xE70F: "edit", 0xE711: "dismiss", 0xE71B: "link",
    0xE720: "mic", 0xE72A: "arrow_right", 0xE72B: "arrow_left", 0xE72C: "arrow_clockwise", 0xE734: "star",
    0xE735: "star*", 0xE73E: "checkmark", 0xE740: "arrow_maximize", 0xE74D: "delete", 0xE74E: "save",
    0xE751: "arrow_enter_left", 0xE765: "keyboard", 0xE767: "speaker_2", 0xE768: "play", 0xE769: "pause",
    0xE76C: "chevron_right", 0xE774: "globe", 0xE77F: "clipboard_paste", 0xE7A7: "arrow_undo",
    0xE7B8: "archive", 0xE7BA: "warning", 0xE7C9: "tap_single", 0xE7E8: "power", 0xE81C: "history",
    0xE896: "arrow_download", 0xE8A7: "open", 0xE8AB: "arrow_swap", 0xE8AC: "rename", 0xE8B7: "folder",
    0xE8BB: "dismiss", 0xE8BD: "chat", 0xE8C8: "copy", 0xE8D2: "text_font_size", 0xE8E4: "text_align_left",
    0xE8EF: "calculator", 0xE90E: "panel_bottom", 0xE915: "circle_small*", 0xE921: "subtract", 0xE946: "info",
    0xE950: "developer_board", 0xEB52: "heart*", 0xF2B7: "local_language",
}
SEGOE = r"C:\Windows\Fonts\SegoeIcons.ttf"
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "fonts", "Icons.ttf")


def box(glyphs, name):
    pen = BoundsPen(glyphs)
    glyphs[name].draw(pen)
    return pen.bounds


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    sources = {}
    for style in ("Regular", "Filled"):
        base = os.path.join(sys.argv[1], f"FluentSystemIcons-{style}")
        font = TTFont(base + ".ttf")
        with open(base + ".json", encoding="utf-8") as f:
            sources[style.lower()] = (json.load(f), font.getBestCmap(), font.getGlyphSet())
    segoe = TTFont(SEGOE)
    wanted, theirs = segoe.getBestCmap(), segoe.getGlyphSet()
    order, cmap, glyphs, advances = [".notdef"], {}, {".notdef": TTGlyphPen(None).glyph()}, {".notdef": 0}
    for code, icon in sorted(ICONS.items()):
        style = "filled" if icon.endswith("*") else "regular"
        names, codes, shapes = sources[style]
        pattern = re.compile(rf"ic_fluent_{icon.rstrip('*')}_(\d+)_{style}")
        sizes = {int(m.group(1)): value for key, value in names.items() if (m := pattern.fullmatch(key))}
        if not sizes:
            sys.exit(f"no Fluent symbol called {icon}")
        # the 20 px drawing has Segoe's line weight; the nearest one otherwise
        shape = codes[sizes[min(sizes, key=lambda s: abs(s - 20))]]
        x0, y0, x1, y1 = box(theirs, wanted[code])
        a0, b0, a1, b1 = box(shapes, shape)
        k = max(x1 - x0, y1 - y0) / max(a1 - a0, b1 - b0)
        move = (k, 0, 0, k, (x0 + x1 - k * (a0 + a1)) / 2, (y0 + y1 - k * (b0 + b1)) / 2)
        recorded = DecomposingRecordingPen(shapes)
        shapes[shape].draw(recorded)
        pen = TTGlyphPen(None)
        recorded.replay(TransformPen(pen, move))
        name = f"uni{code:04X}"
        order.append(name)
        cmap[code] = name
        glyphs[name] = pen.glyph()
        advances[name] = segoe["hmtx"][wanted[code]][0]

    head = segoe["hhea"]
    build = FontBuilder(segoe["head"].unitsPerEm, isTTF=True)
    build.setupGlyphOrder(order)
    build.setupCharacterMap(cmap)
    build.setupGlyf(glyphs)
    table = build.font["glyf"]
    build.setupHorizontalMetrics({n: (advances[n], getattr(table[n], "xMin", 0)) for n in order})
    build.setupHorizontalHeader(ascent=head.ascent, descent=head.descent)
    # without a PostScript name the font database drops the font
    build.setupNameTable({"familyName": "Dictagram Icons", "styleName": "Regular", "psName": "DictagramIcons-Regular",
                          "copyright": "Fluent UI System Icons, (c) Microsoft Corporation, MIT License"})
    build.setupOS2(sTypoAscender=head.ascent, sTypoDescender=head.descent, usWinAscent=head.ascent,
                   usWinDescent=max(-head.descent, 0), usWeightClass=400)
    build.setupPost()
    # the same input gives the same file
    build.font.recalcTimestamp = False
    build.font["head"].created = build.font["head"].modified = 0
    build.save(OUT)
    print(f"{len(cmap)} symbols, {os.path.getsize(OUT)} bytes")


if __name__ == "__main__":
    main()
