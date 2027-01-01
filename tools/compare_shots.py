#!/usr/bin/env python3
"""Compares the pictures `dictagram-render` drew on two systems.

  python tools/compare_shots.py FIRST SECOND [--sheet OUT.png]

A pixel counts when any channel differs by more than SLACK, so rounding in anti-aliasing is not
reported. Exits 1 when a picture differs in more than LIMIT of its pixels or is missing.
--sheet puts the worst picture of both beside a map of where they differ. Needs Pillow.
"""
import os
import sys

from PIL import Image, ImageChops

SLACK, LIMIT = 12, 0.002


def compare(a, b):
    first, second = (Image.open(p).convert("RGBA") for p in (a, b))
    if first.size != second.size:
        return 1.0, 255, None
    channels = ImageChops.difference(first, second).split()
    worst = channels[0]
    for c in channels[1:]:
        worst = ImageChops.lighter(worst, c)
    marked = worst.point(lambda v: 255 if v > SLACK else 0)
    return marked.histogram()[255] / (first.width * first.height), worst.getextrema()[1], marked


def main():
    args = sys.argv[1:]
    sheet = args.pop(args.index("--sheet") + 1) if "--sheet" in args else None
    if sheet:
        args.remove("--sheet")
    if len(args) != 2:
        sys.exit(__doc__)
    first, second = args
    found, missing = [], []
    for name in sorted(os.listdir(first)):
        if not name.endswith(".png"):
            continue
        other = os.path.join(second, name)
        if not os.path.isfile(other):
            missing.append(name)
            continue
        share, most, marked = compare(os.path.join(first, name), other)
        found.append((share, most, name, marked))
    found.sort(key=lambda f: -f[0])
    over = [f for f in found if f[0] > LIMIT]
    for share, most, name, _ in found[:12]:
        print(f"{share:8.3%}  max {most:3}  {name}")
    print(f"{len(found)} compared, {len(over)} over {LIMIT:.1%}, {len(missing)} missing")
    if sheet and found and found[0][3] is not None:
        _, _, name, marked = found[0]
        parts = [Image.open(os.path.join(d, name)).convert("RGBA") for d in (first, second)] + [marked.convert("RGBA")]
        out = Image.new("RGBA", (sum(p.width for p in parts) + 20, parts[0].height), (128, 0, 128, 255))
        x = 0
        for p in parts:
            out.alpha_composite(p, (x, 0))
            x += p.width + 10
        out.save(sheet)
    sys.exit(1 if over or missing else 0)


if __name__ == "__main__":
    main()
