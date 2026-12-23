import os
import subprocess

from PIL import Image, ImageDraw, ImageFont

PANEL = 236
PAD = 56

INK = (244, 246, 250)
DIM = (128, 138, 152)
PANEL_BG = (13, 15, 21)
CARD_BG = (12, 14, 20, 214)
GREEN = (74, 222, 128)
RED = (255, 92, 82)
AMBER = (255, 190, 70)
TOOL_COLORS = {"act": (96, 190, 255), "build": (255, 190, 70), "fill": (186, 150, 255), "check": (74, 222, 128)}

FONT_SPECS = {
    "sans": ["Noto Sans:bold", "DejaVu Sans:bold"],
    "sans_regular": ["Noto Sans:medium", "Noto Sans", "DejaVu Sans"],
    "mono": ["Noto Sans Mono:bold", "DejaVu Sans Mono:bold"],
    "mono_regular": ["Noto Sans Mono", "DejaVu Sans Mono"],
}
_font_files = {}
_fonts = {}


def font_file(kind):
    if kind in _font_files:
        return _font_files[kind]
    env = os.environ.get("HERO_FONT_" + kind.upper())
    if env:
        _font_files[kind] = env
        return env
    for spec in FONT_SPECS[kind]:
        try:
            path = subprocess.run(["fc-match", "-f", "%{file}", spec], capture_output=True, text=True).stdout.strip()
        except FileNotFoundError:
            path = ""
        if path and os.path.exists(path):
            _font_files[kind] = path
            return path
    raise SystemExit(f"no font for {kind}; set HERO_FONT_{kind.upper()}")


def font(kind, size):
    key = (kind, size)
    if key not in _fonts:
        _fonts[key] = ImageFont.truetype(font_file(kind), size)
    return _fonts[key]


def tw(f, s):
    return f.getlength(s)


def fit_text(f, s, width):
    if tw(f, s) <= width:
        return s
    while s and tw(f, s + "\u2026") > width:
        s = s[:-1]
    return s.rstrip() + "\u2026"


def wrap(f, s, width):
    lines, cur = [], ""
    for w in s.split():
        t = (cur + " " + w).strip()
        if tw(f, t) <= width or not cur:
            cur = t
        else:
            lines.append(cur)
            cur = w
    if cur:
        lines.append(cur)
    return lines


def chip(d, x, y, text, f, fg=INK, bg=(12, 14, 20, 205), padx=22, pady=12, anchor="left"):
    asc, desc = f.getmetrics()
    h = asc + desc + 2 * pady
    w = tw(f, text) + 2 * padx
    if anchor == "right":
        x = x - w
    d.rounded_rectangle([x, y, x + w, y + h], radius=h // 2, fill=bg)
    d.text((x + padx, y + pady), text, font=f, fill=fg)
    return w, h


def pill(d, x, y, text, f, color):
    asc, desc = f.getmetrics()
    padx = 18
    h = asc + desc + 12
    w = tw(f, text) + 2 * padx
    d.rounded_rectangle([x, y, x + w, y + h], radius=12, fill=color)
    d.text((x + padx, y + 6), text, font=f, fill=(10, 12, 16))
    return w, h


def panel_base(img):
    W, H = img.size
    d = ImageDraw.Draw(img, "RGBA")
    y0 = H - PANEL
    d.rectangle([0, y0, W, H], fill=PANEL_BG)
    d.rectangle([0, y0, W, y0 + 3], fill=(40, 46, 58))
    return d, y0


def panel_calls(img, history, counter):
    W, H = img.size
    d, y0 = panel_base(img)
    small = font("mono_regular", 34)
    big = font("mono", 50)
    pf = font("mono", 40)
    y = y0 + 22
    for tool, text in history[:-1][-2:]:
        d.text((PAD, y), fit_text(small, f"{tool:<6} {text}", W - 2 * PAD - 300), font=small, fill=DIM)
        y += 46
    if counter:
        cf = font("mono_regular", 30)
        d.text((W - PAD - tw(cf, counter), y0 + 26), counter, font=cf, fill=DIM)
    if history:
        tool, text = history[-1]
        by = H - 34 - 72
        color = RED if tool == "check" and text.startswith("FAIL") else TOOL_COLORS.get(tool, (200, 204, 212))
        pw, ph = pill(d, PAD, by + 2, tool, pf, color)
        d.text((PAD + pw + 26, by), fit_text(big, text, W - 2 * PAD - pw - 26), font=big, fill=INK)


def replay_chips(img, speed, clock):
    W, H = img.size
    d = ImageDraw.Draw(img, "RGBA")
    chip(d, PAD - 8, 34, f"REPLAY  \u00b7  {speed}\u00d7 FASTER", font("sans", 38))
    if clock:
        chip(d, W - PAD + 8, 34, clock, font("mono", 38), anchor="right")


def check_badge(img, verdict, line):
    W, H = img.size
    d = ImageDraw.Draw(img, "RGBA")
    color = RED if verdict == "FAIL" else GREEN
    word = "FAIL" if verdict == "FAIL" else "PASS"
    big = font("sans", 80)
    small = font("sans_regular", 38)
    head = "check: "
    maxw = 860
    lines = wrap(small, line, maxw) if line else []
    if len(lines) > 2:
        lines = [lines[0], fit_text(small, " ".join(lines[1:]), maxw)]
    hw = tw(big, head) + tw(big, word)
    bw = max([hw] + [tw(small, s) for s in lines]) + 2 * 40
    asc, desc = big.getmetrics()
    bh = 22 + asc + desc + len(lines) * 50 + 26
    x0, y0 = PAD - 8, 124
    d.rounded_rectangle([x0, y0, x0 + bw, y0 + bh], radius=26, fill=(10, 12, 18, 232), outline=color + (255,), width=5)
    d.text((x0 + 40, y0 + 16), head, font=big, fill=INK)
    d.text((x0 + 40 + tw(big, head), y0 + 16), word, font=big, fill=color)
    y = y0 + 16 + asc + desc + 4
    for s in lines:
        d.text((x0 + 40, y), s, font=small, fill=(225, 229, 236))
        y += 50


def bottom_shade(img, height, strength=232):
    W, H = img.size
    grad = Image.new("L", (1, height))
    for y in range(height):
        grad.putpixel((0, y), int(strength * (y / max(1, height - 1)) ** 1.4))
    shade = Image.new("RGBA", (W, height), (8, 10, 14, 255))
    shade.putalpha(grad.resize((W, height)))
    img.paste(shade, (0, H - height), shade)


def prompt_layout(width, prompt, brand, scale=1.0):
    s = lambda v: int(round(v * scale))
    pf = font("sans_regular", s(40))
    bw = tw(font("sans", s(46)), brand) + s(48) if brand else 0
    lines = wrap(pf, "\u201c" + prompt + "\u201d", width - 2 * s(PAD) - bw)
    return lines, s(30) + s(36) + s(54) * len(lines) + s(26)


def hero_overlay(img, prompt, headline, subline, brand, scale=1.0):
    W, H = img.size
    s = lambda v: int(round(v * scale))
    lines, band = prompt_layout(W, prompt, brand, scale)
    top = Image.new("RGBA", (W, band + s(40)), (10, 12, 18, 0))
    td = ImageDraw.Draw(top)
    td.rectangle([0, 0, W, band], fill=(10, 12, 18, 212))
    for y in range(s(40)):
        td.line([(0, band + y), (W, band + y)], fill=(10, 12, 18, int(212 * (1 - y / s(40)) ** 2)))
    img.paste(top, (0, 0), top)
    bottom_shade(img, s(330))
    d = ImageDraw.Draw(img, "RGBA")
    d.text((s(PAD), s(30)), "PROMPT", font=font("sans", s(26)), fill=(140, 200, 255))
    pf = font("sans_regular", s(40))
    y = s(30) + s(36)
    for line in lines:
        d.text((s(PAD), y), line, font=pf, fill=INK)
        y += s(54)
    if brand:
        bf = font("sans", s(46))
        d.text((W - s(PAD) - tw(bf, brand), s(26)), brand, font=bf, fill=(255, 255, 255))
    hf = font("sans", s(78))
    sf = font("sans_regular", s(46))
    d.text((s(PAD), H - s(196)), headline, font=hf, fill=INK)
    x = s(PAD)
    for part, color in subline:
        d.text((x, H - s(86)), part, font=sf, fill=color)
        x += tw(sf, part)


def final_panel(img, verdict_text, verdict_color, detail):
    W, H = img.size
    d, y0 = panel_base(img)
    big = font("sans", 72)
    small = font("sans_regular", 42)
    head = "check: "
    d.text((PAD, y0 + 30), head, font=big, fill=INK)
    d.text((PAD + tw(big, head), y0 + 30), verdict_text, font=big, fill=verdict_color)
    d.text((PAD, y0 + 142), fit_text(small, detail, W - 2 * PAD), font=small, fill=(200, 206, 216))
