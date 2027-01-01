#!/usr/bin/env python3
"""Cuts a rectangle out of a picture and enlarges it, to look at details of a screenshot.

    tools/sandbox/crop.py IN.png OUT.png X,Y,WIDTH,HEIGHT [SCALE]
    tools/sandbox/crop.py IN.png --pixel X,Y [X,Y ...]

The first form writes the rectangle enlarged SCALE times (default 3) without smoothing.
The second prints the colour of single pixels. Needs Pillow (`pip install pillow`).
"""
import sys

from PIL import Image


def main(arguments):
    if len(arguments) >= 3 and arguments[1] == "--pixel":
        image = Image.open(arguments[0]).convert("RGBA")
        for point in arguments[2:]:
            x, y = (int(number) for number in point.split(","))
            r, g, b, a = image.getpixel((x, y))
            print(f"{x},{y}: #{r:02x}{g:02x}{b:02x} alpha {a}")
        return 0
    if len(arguments) not in (3, 4):
        print(__doc__, file=sys.stderr)
        return 2
    x, y, width, height = (int(number) for number in arguments[2].split(","))
    scale = int(arguments[3]) if len(arguments) == 4 else 3
    image = Image.open(arguments[0]).crop((x, y, x + width, y + height))
    image = image.resize((width * scale, height * scale), Image.NEAREST)
    image.save(arguments[1])
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
