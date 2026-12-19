"""Draws the launcher icon (liquid emerald blob + plus) at every mipmap density.

    python3 tools/make_icon.py
"""
import os
from PIL import Image, ImageDraw, ImageFilter

S = 1024
ROOT = os.path.join(os.path.dirname(__file__), "..")


def blob(img, cx, cy, r, color, alpha):
    layer = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(layer).ellipse((cx - r, cy - r, cx + r, cy + r), fill=color + (alpha,))
    img.alpha_composite(layer.filter(ImageFilter.GaussianBlur(r * 0.45)))


def icon():
    img = Image.new("RGBA", (S, S), (13, 31, 23, 255))
    blob(img, 260, 820, 420, (7, 21, 15), 255)
    blob(img, 180, 160, 420, (14, 90, 64), 255)
    blob(img, 560, 560, 330, (10, 125, 85), 255)
    blob(img, 900, 120, 380, (18, 147, 106), 255)
    blob(img, 820, 220, 220, (92, 214, 164), 150)
    d = ImageDraw.Draw(img)
    w, L = 96, 200
    c = S // 2
    d.rounded_rectangle((c - w // 2, c - L, c + w // 2, c + L), radius=w // 2, fill="white")
    d.rounded_rectangle((c - L, c - w // 2, c + L, c + w // 2), radius=w // 2, fill="white")
    return img


def rounded(img, radius):
    mask = Image.new("L", img.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, img.size[0] - 1, img.size[1] - 1), radius=radius, fill=255)
    out = Image.new("RGBA", img.size, (0, 0, 0, 0))
    out.paste(img, (0, 0), mask)
    return out


def main():
    base = icon()
    for name, px in {"mdpi": 48, "hdpi": 72, "xhdpi": 96, "xxhdpi": 144, "xxxhdpi": 192}.items():
        folder = os.path.join(ROOT, "res", f"mipmap-{name}")
        os.makedirs(folder, exist_ok=True)
        sq = base.resize((px, px), Image.LANCZOS)
        rounded(sq, int(px * 0.23)).save(os.path.join(folder, "ic_launcher.png"))
        mask = Image.new("L", (px, px), 0)
        ImageDraw.Draw(mask).ellipse((0, 0, px - 1, px - 1), fill=255)
        rnd = Image.new("RGBA", (px, px), (0, 0, 0, 0))
        rnd.paste(sq, (0, 0), mask)
        rnd.save(os.path.join(folder, "ic_launcher_round.png"))
    rounded(base.resize((512, 512), Image.LANCZOS), 118).save(os.path.join(ROOT, "docs", "icon.png"))


if __name__ == "__main__":
    os.makedirs(os.path.join(ROOT, "docs"), exist_ok=True)
    main()
