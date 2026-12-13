"""Inszeniert die Roh-Screenshots von `dingdong.exe --screenshots` für die README.

Aufruf:  python compose.py <roh-ordner> <ziel-ordner>
Braucht: Pillow (pip install pillow)

Die Fenster bekommen runde Ecken, Rahmen und Schatten und werden auf einen
selbst erzeugten Farbverlauf gesetzt (kein fremdes Hintergrundbild).
Alle Maße in Pixeln bei 200 % (die Roh-Bilder sind doppelt aufgelöst).
"""

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

RAW, OUT = Path(sys.argv[1]), Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)

RADIUS = 16  # Eckenradius der Windows-11-Fenster (8 px × 2)
BORDER = {"dunkel": (58, 58, 58), "hell": (214, 214, 214)}
BACKDROP = {
    # (Verlauf oben links, unten rechts, Lichtschein 1, Lichtschein 2)
    "dunkel": ((18, 28, 40), (40, 30, 58), (40, 110, 160), (120, 70, 150)),
    "hell": ((228, 236, 246), (245, 233, 241), (170, 205, 240), (240, 190, 220)),
}


def font(size):
    for name in ("segoeuivf.ttf", "segoeui.ttf", "DejaVuSans.ttf"):
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            continue
    return ImageFont.load_default()


def backdrop(width, height, theme):
    """Diagonaler Farbverlauf mit zwei weichen Lichtscheinen."""
    top, bottom, glow1, glow2 = BACKDROP[theme]
    small = Image.new("RGB", (64, 36))
    for y in range(36):
        for x in range(64):
            t = (x / 63 + y / 35) / 2
            small.putpixel((x, y), tuple(int(a + (b - a) * t) for a, b in zip(top, bottom)))
    image = small.resize((width, height), Image.BICUBIC)
    glow = Image.new("RGB", (width, height), (0, 0, 0))
    d = ImageDraw.Draw(glow)
    d.ellipse((-width * 0.15, -height * 0.4, width * 0.55, height * 0.6), fill=glow1)
    d.ellipse((width * 0.55, height * 0.35, width * 1.2, height * 1.3), fill=glow2)
    glow = glow.filter(ImageFilter.GaussianBlur(min(width, height) * 0.25))
    mask = glow.convert("L").point(lambda v: int(v * 0.35))
    image.paste(glow, (0, 0), mask)
    return image


def window(name, theme):
    """Roh-Bild mit runden Ecken und 2-px-Rahmen (RGBA)."""
    raw = Image.open(RAW / f"{name}-{theme}.png").convert("RGBA")
    mask = Image.new("L", raw.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, raw.width - 1, raw.height - 1), RADIUS, fill=255)
    raw.putalpha(mask)
    ImageDraw.Draw(raw).rounded_rectangle((0, 0, raw.width - 1, raw.height - 1), RADIUS, outline=BORDER[theme], width=2)
    return raw


def place(canvas, win, x, y, theme):
    """Fenster mit weichem Schatten auf den Hintergrund setzen."""
    strength = 150 if theme == "dunkel" else 70
    shadow = Image.new("RGBA", (win.width + 160, win.height + 160), (0, 0, 0, 0))
    alpha = win.getchannel("A").point(lambda v: strength if v else 0)
    shadow.paste((0, 0, 0, 255), (80, 80), alpha)
    shadow = shadow.filter(ImageFilter.GaussianBlur(28))
    canvas.alpha_composite(shadow, (x - 80, y - 80 + 16))
    canvas.alpha_composite(win, (x, y))


def taskbar(canvas, theme, ringing):
    """Angedeuteter Infobereich der Taskleiste unten rechts mit Glocke und Uhrzeit."""
    width, height = canvas.size
    bar_h = 96
    bar = Image.new("RGBA", (width, bar_h), (32, 32, 32, 230) if theme == "dunkel" else (243, 243, 243, 235))
    canvas.alpha_composite(bar, (0, height - bar_h))
    d = ImageDraw.Draw(canvas)
    text = (255, 255, 255) if theme == "dunkel" else (26, 26, 26)
    clock_x = width - 200
    d.text((clock_x, height - bar_h + 18), "18:56", font=font(24), fill=text)
    d.text((clock_x - 14, height - bar_h + 50), "17.12.2026", font=font(22), fill=text)
    icon = Image.open(RAW / f"tray-{'klingelt' if ringing else 'ruhig'}-{theme}.png").convert("RGBA")
    canvas.alpha_composite(icon, (clock_x - 70, height - bar_h + (bar_h - icon.height) // 2))
    return height - bar_h


def save(image, name):
    image.convert("RGB").save(OUT / f"{name}.webp", quality=92, method=6)


# Titelbild: Hinweisfenster und Flyout über der Taskleiste
for theme in ("dunkel", "hell"):
    flyout = window("flyout-titel", theme)
    popup = window("popup-vorwarnung", theme)
    canvas = backdrop(1600, flyout.height + 96 + 40 + 110, theme).convert("RGBA")
    bar_top = taskbar(canvas, theme, ringing=True)
    place(canvas, flyout, canvas.width - flyout.width - 48, bar_top - flyout.height - 40, theme)
    place(canvas, popup, 130, (bar_top - popup.height) // 2 + 10, theme)
    save(canvas, f"titel-{theme}")

# Einzelne Zustände des Hinweisfensters als Kacheln
for theme in ("dunkel", "hell"):
    for state in ("vorwarnung", "aufgedreht", "kompakt", "bereit", "gong"):
        win = window(f"popup-{state}", theme)
        canvas = backdrop(960, 520, theme).convert("RGBA")
        place(canvas, win, (canvas.width - win.width) // 2, (canvas.height - win.height) // 2 - 8, theme)
        save(canvas, f"{state}-{theme}")

# Flyout: Hauptansicht und Einrichtung nebeneinander
for theme in ("dunkel", "hell"):
    main, setup = window("flyout", theme), window("einrichtung", theme)
    canvas = backdrop(main.width + setup.width + 360, setup.height + 220, theme).convert("RGBA")
    place(canvas, main, 120, canvas.height - main.height - 110, theme)
    place(canvas, setup, 240 + main.width, 110, theme)
    save(canvas, f"flyout-{theme}")

# Zeiten: Ansicht „Zeiten“ (am PC und online) und Formular „Ausnahme“ nebeneinander
for theme in ("dunkel", "hell"):
    wins = [window(n, theme) for n in ("zeiten", "ausnahme", "zeiten-online")]
    tallest = max(w.height for w in wins)
    canvas = backdrop(sum(w.width for w in wins) + 4 * 100, tallest + 200, theme).convert("RGBA")
    x = 100
    for w in wins:
        place(canvas, w, x, 100 + (tallest - w.height) // 2, theme)
        x += w.width + 100
    save(canvas, f"zeiten-{theme}")

# Erster Start: Begrüßung
for theme in ("dunkel", "hell"):
    win = window("willkommen", theme)
    canvas = backdrop(win.width + 320, win.height + 200, theme).convert("RGBA")
    place(canvas, win, 160, 100, theme)
    save(canvas, f"willkommen-{theme}")

# Animation: Drehregler dreht hoch (dunkel)
frames = []
for i in range(24):
    win = window(f"anim-{i:02}", "dunkel")
    if i == 0:
        base = backdrop(1040, 560, "dunkel").convert("RGBA")
    canvas = base.copy()
    place(canvas, win, (canvas.width - win.width) // 2, (canvas.height - win.height) // 2 - 8, "dunkel")
    frames.append(canvas.convert("RGB"))
frames[0].save(OUT / "vorwarnung.webp", save_all=True, append_images=frames[1:], duration=100, loop=0, quality=90, method=6)

# Tray-Symbol: ruhig und klingelnd auf dunkler und heller Taskleiste
strip = Image.new("RGBA", (4 * 112, 96), (0, 0, 0, 0))
for i, (theme, state) in enumerate([("dunkel", "ruhig"), ("dunkel", "klingelt"), ("hell", "ruhig"), ("hell", "klingelt")]):
    tile = Image.new("RGBA", (96, 96), (32, 32, 32, 255) if theme == "dunkel" else (243, 243, 243, 255))
    mask = Image.new("L", (96, 96), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, 95, 95), 16, fill=255)
    icon = Image.open(RAW / f"tray-{state}-{theme}.png").convert("RGBA")
    tile.alpha_composite(icon, ((96 - icon.width) // 2, (96 - icon.height) // 2))
    tile.putalpha(mask)
    strip.alpha_composite(tile, (i * 112, 0))
strip.save(OUT / "tray.png")

print("Fertig:", ", ".join(sorted(p.name for p in OUT.iterdir())))
