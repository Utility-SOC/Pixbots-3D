#!/usr/bin/env python3
"""Draw the same scenes every time and compare them with saved reference pictures, without opening a window.

    python3 tools/picture_check.py                    compare the release build with tools/pictures
    python3 tools/picture_check.py PROGRAM            compare that program
    python3 tools/picture_check.py --with OTHER       compare with another program instead (exact: for a change that must not alter any picture)
    python3 tools/picture_check.py --save             the looks were changed on purpose: save new references

With --fixed-fps and a seed, the same program draws the same pixels on the same machine. Another graphics card (or Mesa's software renderer) rounds differently, so the saved pictures allow a small difference; --with allows only a speck. Pictures that fail are kept, with a third one showing where.
Needs Python's Pillow."""
import argparse, os, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

from PIL import Image, ImageChops, ImageFilter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SAVED = os.path.join(ROOT, "tools", "pictures")
SIZE = "1280x720"  # what the HUD is laid out for; saved at half that
# name: (scenario, switches)
SCENES = {
    "title": ("wait 1; shot a", ["--new-game"]),
    "fight": ("confirm; until fighting; autopilot on; wait 6; shot a", ["--kit", "aegis"]),
    "city": ("confirm; until fighting; autopilot on; wait 4; shot a", ["--kit", "shadow", "--start-wave", "5", "--terrain", "city"]),
    "garage": ("wait 2; shot a", ["--garage", "--kit", "velocity"]),
    "garage3d": ("wait 3; shot a", ["--garage", "--garage-3d", "--kit", "heartwood"]),
    "carrier": ("wait 6; shot a", ["--carrier-duel"]),
    "menu": ("wait 1; shot a", ["--menu", "settings"]),
}
# a pixel counts when a channel is off by more than FAR after a slight blur (which forgives edges a pixel apart); a scene fails above SHARE of them
FAR, SHARE = 40, 0.01
# --with: the city scene has a far-off speck (16 pixels) that differs from frame to frame, even within one run: four blocks of a piece of scenery meet
# in one pixel, and sometimes the wall behind them shows through. Nothing in the game's state changes with it
SPECK = 40


def draw(program, scene, folder):
    script, switches = SCENES[scene]
    data = os.path.join(folder, "data_" + scene)
    os.makedirs(data, exist_ok=True)
    cmd = [program, "--mute", "--headless-gl", "--no-story", "--size", SIZE, "--seed", "1", "--fixed-fps", "30", "--build", "starter"]
    cmd += switches + ["--scenario", script, "--shot", os.path.join(folder, scene + ".ppm")]
    p = subprocess.run(cmd, cwd=ROOT, env=dict(os.environ, PIXBOTS3D_DATA=data), capture_output=True, text=True, timeout=240)
    out = os.path.join(folder, scene + "_00_a.ppm")
    if p.returncode or not os.path.exists(out):
        raise RuntimeError(f"{scene}: no picture (exit {p.returncode})\n" + (p.stdout + p.stderr)[-800:])
    return Image.open(out).convert("RGB")


def draw_all(program):
    folder = tempfile.mkdtemp(prefix="pixbots-pictures-")
    with ThreadPoolExecutor(2) as pool:
        return dict(zip(SCENES, pool.map(lambda s: draw(program, s, folder), SCENES)))


def half(im):
    return im.resize((im.size[0] // 2, im.size[1] // 2), Image.BOX)


def share_off(a, b, exact):
    """How much of the picture differs (0 to 1), and a mask of where."""
    if a.size != b.size:
        return 1.0, None
    if not exact:
        a, b = (x.filter(ImageFilter.BoxBlur(1)) for x in (a, b))
    r, g, bl = ImageChops.difference(a, b).split()
    worst = ImageChops.lighter(ImageChops.lighter(r, g), bl)
    mask = worst.point(lambda v: 255 if v > (0 if exact else FAR) else 0)
    return mask.histogram()[255] / (a.size[0] * a.size[1]), mask


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("program", nargs="?", default=os.path.join(ROOT, "target", "release", "pixbots"))
    ap.add_argument("--with", dest="other", metavar="PROGRAM")
    ap.add_argument("--save", action="store_true")
    a = ap.parse_args()
    now = draw_all(os.path.abspath(a.program))
    if a.save:
        os.makedirs(SAVED, exist_ok=True)
        for name, im in now.items():
            half(im).save(os.path.join(SAVED, name + ".png"), optimize=True)
        print(f"saved {len(now)} references in {SAVED}")
        return 0
    want = draw_all(os.path.abspath(a.other)) if a.other else {n: Image.open(os.path.join(SAVED, n + ".png")).convert("RGB") for n in SCENES}
    if not a.other:
        now = {n: half(im) for n, im in now.items()}
    limit, bad = SPECK / (1280 * 720) if a.other else SHARE, []
    for name in SCENES:
        off, mask = share_off(want[name], now[name], bool(a.other))
        print(f"{name:9} {off * 100:6.2f}% differs{f' ({round(off * 1280 * 720)} pixels)' if a.other and off else ''}{'' if off <= limit else '   DIFFERENT'}")
        if off > limit:
            bad.append((name, mask))
    if bad:
        folder = os.path.join(ROOT, "target", "pictures")
        os.makedirs(folder, exist_ok=True)
        for name, mask in bad:
            want[name].save(os.path.join(folder, name + "_reference.png"))
            now[name].save(os.path.join(folder, name + "_now.png"))
            if mask:
                mask.save(os.path.join(folder, name + "_where.png"))
        print(f"picture check: {len(bad)} scene(s) DIFFERENT, see {folder}")
        return 1
    print("picture check: PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
