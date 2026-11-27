#!/usr/bin/env python3
"""Store art from the game's own key art (the title screen's night shot, no UI): Steam's capsules and library art, and the itch.io cover.

Usage: python3 -I tools/store/make_capsules.py KEY_ART.png OUT_DIR
KEY_ART is a 1920x1080 render with the bot in the right third (pixbots --size 1920x1080 --new-game --new-game-at title --shot ..., taken before
the menu fades in). Sizes follow Steamworks' graphical asset rules (2026): the library hero carries no text, the library logo is a transparent
PNG, every other capsule carries the game's name.
"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

AMBER = (255, 196, 64)
GLOW = (255, 140, 26)
FONT = "/usr/share/fonts/truetype/lato/Lato-Black.ttf"
TAG_FONT = "/usr/share/fonts/truetype/lato/Lato-Semibold.ttf"
TAGLINE = "A TOY-TABLE WAR IN THE BACK OF A GAME SHOP"

# (name, width, height, bot focus: x share of the key art to keep in view, logo placement)
SIZES = [
    ("steam_header_capsule", 920, 430, 0.52, "left"),
    ("steam_small_capsule", 462, 174, 0.50, "left"),
    ("steam_main_capsule", 1232, 706, 0.52, "left"),
    ("steam_vertical_capsule", 748, 896, 0.64, "top"),
    ("steam_library_capsule", 600, 900, 0.64, "top"),
    ("itch_cover", 630, 500, 0.62, "top"),
    ("trailer_end_card", 1920, 1080, 0.52, "left"),
]


def font(path, size):
    try:
        return ImageFont.truetype(path, size)
    except OSError:
        return ImageFont.load_default()


def crop_to(art, w, h, focus_x):
    """The largest crop of `art` with the aspect w:h that keeps focus_x (a share of the width) in view, scaled to w x h."""
    aw, ah = art.size
    if aw / ah > w / h:
        cw, ch = int(ah * w / h), ah
    else:
        cw, ch = aw, int(aw * h / w)
    cx = min(max(int(focus_x * aw - cw / 2), 0), aw - cw)
    cy = (ah - ch) // 2
    return art.crop((cx, cy, cx + cw, cy + ch)).resize((w, h), Image.LANCZOS)


def logo(text_h, tagline=True):
    """The logo on a transparent sheet: a warm glow, a drop shadow, the letters; the tagline under it."""
    f = font(FONT, text_h)
    tf = font(TAG_FONT, max(int(text_h * 0.16), 9))
    tw = int(f.getlength("PIXBOTS"))
    tag_w = int(tf.getlength(TAGLINE))
    pad = int(text_h * 0.35)
    w = max(tw, tag_w) + pad * 2
    h = int(text_h * (1.55 if tagline else 1.2)) + pad * 2
    sheet = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(glow).text((pad, pad), "PIXBOTS", font=f, fill=GLOW + (210,))
    sheet = Image.alpha_composite(sheet, glow.filter(ImageFilter.GaussianBlur(text_h * 0.12)))
    d = ImageDraw.Draw(sheet)
    off = max(int(text_h * 0.04), 2)
    d.text((pad + off, pad + off), "PIXBOTS", font=f, fill=(0, 0, 0, 170))
    d.text((pad, pad), "PIXBOTS", font=f, fill=AMBER + (255,))
    if tagline:
        d.text((pad + 3, pad + int(text_h * 1.18)), TAGLINE, font=tf, fill=(235, 238, 245, 235))
    return sheet.crop(sheet.getbbox() or (0, 0, w, h))


def capsule(art, w, h, focus, where):
    img = crop_to(art, w, h, focus).convert("RGBA")
    # a soft shade where the logo sits, so it reads on any crop
    shade = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    sd = ImageDraw.Draw(shade)
    steps = 40
    for i in range(steps):
        a = int(150 * (1 - i / steps) ** 1.5)
        if where == "left":
            x0, x1 = int(w * 0.6 * i / steps), int(w * 0.6 * (i + 1) / steps)
            sd.rectangle((x0, 0, x1, h), fill=(5, 7, 16, a))
        else:
            y0, y1 = int(h * 0.45 * i / steps), int(h * 0.45 * (i + 1) / steps)
            sd.rectangle((0, y0, w, y1), fill=(5, 7, 16, a))
    img = Image.alpha_composite(img, shade)
    small = h < 200
    lg = logo(int(h * (0.30 if where == "left" else 0.11) if not small else h * 0.36), tagline=not small)
    max_w = int(w * (0.46 if where == "left" else 0.86))
    if lg.width > max_w:
        lg = lg.resize((max_w, int(lg.height * max_w / lg.width)), Image.LANCZOS)
    if where == "left":
        pos = (int(w * 0.05), (h - lg.height) // 2 - int(h * 0.04))
    else:
        pos = ((w - lg.width) // 2, int(h * 0.05))
    img.alpha_composite(lg, pos)
    return img.convert("RGB")


def main():
    art = Image.open(sys.argv[1]).convert("RGB")
    out = Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    for name, w, h, focus, where in SIZES:
        capsule(art, w, h, focus, where).save(out / f"{name}.png")
        print(f"{name}.png {w}x{h}")
    # the library hero: no text (Steam lays the logo over it), 3840x1240
    crop_to(art, 3840, 1240, 0.6).save(out / "steam_library_hero.png")
    print("steam_library_hero.png 3840x1240 (upscaled from 1080p: re-render at 4K for the final)")
    # the library logo: transparent, 1280 wide at most, 720 tall at most
    lg = logo(300, tagline=False)
    scale = min(1280 / lg.width, 720 / lg.height, 1.0)
    lg.resize((int(lg.width * scale), int(lg.height * scale)), Image.LANCZOS).save(out / "steam_library_logo.png")
    print("steam_library_logo.png (transparent)")


if __name__ == "__main__":
    main()
