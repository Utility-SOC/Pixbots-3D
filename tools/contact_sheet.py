#!/usr/bin/env python3
"""Put pictures on one captioned page, in order, so a run can be looked at in one go.

    python3 -I tools/contact_sheet.py OUT.png IMAGE... [--stamps FILE] [--cols 2] [--width 640]
    python3 -I tools/contact_sheet.py --self-test

Each picture's caption is its line from the stamps file (the `.txt` the game writes beside its screenshots: "PATH: game 6.67 s, wave 6,
fighting, table industrial"), matched by file name without the extension, else the file name. PPM, PNG and JPEG all work.
"""
import os
import sys

from PIL import Image, ImageDraw

CAPTION_H = 22


def read_stamps(path):
    """{file stem: caption} from a stamps file; missing file -> {}."""
    out = {}
    if not path or not os.path.exists(path):
        return out
    with open(path) as f:
        for line in f:
            if ": " not in line:
                continue
            name, caption = line.rstrip("\n").split(": ", 1)
            out[os.path.splitext(os.path.basename(name))[0]] = caption
    return out


def sheet(images, out, stamps=None, cols=2, width=640):
    caps = read_stamps(stamps)
    tiles = []
    for p in images:
        im = Image.open(p).convert("RGB")
        h = max(1, round(im.height * width / im.width))
        stem = os.path.splitext(os.path.basename(p))[0]
        tiles.append((im.resize((width, h)), f"{stem}: {caps[stem]}" if stem in caps else stem))
    if not tiles:
        raise SystemExit("no pictures")
    cols = max(1, min(cols, len(tiles)))
    rows = (len(tiles) + cols - 1) // cols
    cell_h = max(t[0].height for t in tiles) + CAPTION_H
    page = Image.new("RGB", (cols * width, rows * cell_h), (18, 18, 22))
    d = ImageDraw.Draw(page)
    for i, (im, cap) in enumerate(tiles):
        x, y = (i % cols) * width, (i // cols) * cell_h
        page.paste(im, (x, y))
        d.text((x + 6, y + im.height + 5), cap[: width // 6], fill=(235, 225, 160))
    page.save(out)
    return page.size, len(tiles)


def self_test():
    import tempfile
    d = tempfile.mkdtemp()
    a, b = os.path.join(d, "s_00_before.ppm"), os.path.join(d, "s_01_after.png")
    Image.new("RGB", (100, 50), (255, 0, 0)).save(a)
    Image.new("RGB", (100, 50), (0, 0, 255)).save(b)
    st = os.path.join(d, "s.txt")
    with open(st, "w") as f:
        f.write(f"{a}: game 1.00 s, wave 5, fighting, table mat\n")
    caps = read_stamps(st)
    assert caps == {"s_00_before": "game 1.00 s, wave 5, fighting, table mat"}, caps
    size, n = sheet([a, b], os.path.join(d, "sheet.png"), st, cols=2, width=200)
    assert n == 2 and size == (400, 100 + CAPTION_H), size
    px = Image.open(os.path.join(d, "sheet.png")).getpixel((10, 10))
    assert px[0] > 200 and px[2] < 50, px
    print("contact_sheet self-test: ok")


if __name__ == "__main__":
    args = sys.argv[1:]
    if args == ["--self-test"]:
        self_test()
        sys.exit(0)
    opts = {"--stamps": None, "--cols": "2", "--width": "640"}
    rest = []
    i = 0
    while i < len(args):
        if args[i] in opts and i + 1 < len(args):
            opts[args[i]] = args[i + 1]
            i += 2
        else:
            rest.append(args[i])
            i += 1
    if len(rest) < 2:
        print(__doc__)
        sys.exit(2)
    size, n = sheet(rest[1:], rest[0], opts["--stamps"], int(opts["--cols"]), int(opts["--width"]))
    print(f"{rest[0]}: {n} picture(s), {size[0]}x{size[1]}")
