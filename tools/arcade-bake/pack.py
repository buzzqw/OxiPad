#!/usr/bin/env python3
"""Ripulisce, rifila e comprime in WebP i fogli di `arcade-bake bake`.

    python3 pack.py CARTELLA [CARTELLA...] USCITA
"""
import sys
from pathlib import Path

from PIL import Image, ImageChops

FLOOR = 9  # alfa sotto cui un'ombra è solo rumore del campionamento
FADE = 10  # pixel in cui l'ombra sfuma prima del bordo del fotogramma
WIDTH = 1400


def read(folder: Path) -> dict:
    sheets, name = {}, None
    for line in (folder / "index.txt").read_text().splitlines():
        if line.startswith("@"):
            name, *head = line[1:].split()
            sheets[name] = (folder, head, [])
        elif line.strip():
            sheets[name][2].append([int(v) for v in line.split()])
    return sheets


def clean(frame: Image.Image) -> Image.Image:
    """Toglie il rumore dall'ombra e la sfuma ai bordi; il modello,
    opaco, non cambia."""
    alpha = frame.getchannel("A").point(lambda a: max(0, a - FLOOR) * 255 // (255 - FLOOR))
    w, h = frame.size
    ramp = Image.new("L", (w, h))
    ramp.putdata([
        min(255, 255 * (min(x, y, w - 1 - x, h - 1 - y) + 1) // FADE) for y in range(h) for x in range(w)
    ])
    # La sfumatura vale solo dove l'immagine è ombra, cioè trasparente.
    shadow = ImageChops.multiply(alpha, ramp)
    solid = alpha.point(lambda a: 255 if a > 190 else 0)
    frame.putalpha(Image.composite(alpha, shadow, solid))
    return frame


def main() -> int:
    *sources, out = map(Path, sys.argv[1:])
    if not sources:
        print(__doc__, file=sys.stderr)
        return 2
    sheets = {}
    for source in sources:
        sheets.update(read(source))
    out.mkdir(parents=True, exist_ok=True)
    index, total = [], 0
    for name, (folder, head, rows) in sheets.items():
        atlas = Image.open(folder / f"{name}.png").convert("RGBA")
        full = len(rows) > 1 or name == "castle"
        frames = []
        for x, y, w, h, tx, ty in rows:
            frame = atlas.crop((x, y, x + w, y + h))
            if full and name not in ("tile", "gem"):
                frame = clean(frame)
            box = frame.getchannel("A").getbbox() or (0, 0, 1, 1)
            frames.append((frame.crop(box), tx + box[0], ty + box[1]))
        index.append(" ".join([f"@{name}", *head]))
        x = y = row = 0
        spots = []
        for frame, tx, ty in frames:
            if x + frame.width > WIDTH:
                x, y, row = 0, y + row + 2, 0
            spots.append((x, y))
            index.append(f"{x} {y} {frame.width} {frame.height} {tx} {ty}")
            x, row = x + frame.width + 2, max(row, frame.height)
        width = max(s[0] + f[0].width for s, f in zip(spots, frames))
        sheet = Image.new("RGBA", (width, y + row))
        for spot, (frame, _, _) in zip(spots, frames):
            sheet.paste(frame, spot)
        path = out / f"{name}.webp"
        sheet.save(path, quality=80, alpha_quality=80, method=6)
        total += path.stat().st_size
    (out / "index.txt").write_text("\n".join(index) + "\n")
    print(f"{len(sheets)} fogli, {total / 1024:.0f} KiB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
