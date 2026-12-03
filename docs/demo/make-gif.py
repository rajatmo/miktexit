"""Makes docs/demo/demo.gif, the animation in the README.

    cargo build --release -p miktexit
    python docs/demo/make-gif.py

The real program is run once for each step: it is given the keys typed so
far, typesets, takes a picture of its own window and exits. `--clean`
keeps the user's history and preferences out of the pictures. Needs
Python with Pillow, and TeX for the preview.
"""

import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

root = Path(__file__).resolve().parent.parent.parent
program = root / "target" / "release" / ("miktexit.exe" if sys.platform == "win32" else "miktexit")

# What is typed, a few keys at a time, with what to say under the window.
# `<R>`, `<D>`, `<TAB>` are arrow keys and Tab (see the key scripts in
# crates/core/src/editor/keys.rs).
STEPS = [
    ("x=", "Type as usual"),
    (r"\fr", r"\ starts a command; Tab completes it"),
    ("ac", None),
    (" ", "Space inserts it: the cursor is in the numerator"),
    ("-b", None),
    (r"\pm ", None),
    (r"\sqrt", r"\sqrt, or Alt+M S"),
    (" ", None),
    ("b^2", "^ for a superscript"),
    ("<R>", "→ leaves it"),
    ("-4ac", None),
    ("<D>", "↓ to the denominator"),
    ("2a", "Typeset by your own TeX, ready to copy as SVG, PDF, PNG or LaTeX"),
]
WIDTH = 1000  # of the finished animation, in pixels
PER_STEP_MS, LAST_MS = 900, 3500


def caption(image, text):
    """The picture with a line of text under it."""
    height = 44
    out = Image.new("RGB", (image.width, image.height + height), (24, 25, 29))
    out.paste(image, (0, 0))
    if text:
        try:
            font = ImageFont.truetype("segoeui.ttf" if sys.platform == "win32" else "DejaVuSans.ttf", 20)
        except OSError:
            font = ImageFont.load_default()
        draw = ImageDraw.Draw(out)
        box = draw.textbbox((0, 0), text, font=font)
        draw.text(((image.width - box[2]) / 2, image.height + (height - box[3]) / 2 - 2), text, font=font, fill=(214, 218, 228))
    return out


frames, typed, said = [], "", None
with tempfile.TemporaryDirectory() as tmp:
    for number, (keys, text) in enumerate(STEPS):
        typed += keys
        said = text or said
        shot = Path(tmp) / f"{number}.png"
        subprocess.run(
            [str(program), "--clean", "--show", "default", "--keys", typed, "--screenshot", str(shot)],
            check=True,
            timeout=120,
        )
        image = Image.open(shot).convert("RGB")
        image = image.resize((WIDTH, round(image.height * WIDTH / image.width)), Image.LANCZOS)
        frames.append(caption(image, said))
        print(f"{number + 1}/{len(STEPS)}  {typed!r}")

# One palette for every frame keeps the file small and the colours steady.
palette = frames[-1].quantize(colors=128, method=Image.MEDIANCUT, dither=Image.NONE)
frames = [f.quantize(palette=palette, dither=Image.NONE) for f in frames]
out = root / "docs" / "demo" / "demo.gif"
frames[0].save(
    out,
    save_all=True,
    append_images=frames[1:],
    duration=[PER_STEP_MS] * (len(frames) - 1) + [LAST_MS],
    loop=0,
    optimize=True,
)
print(f"Wrote {out} ({out.stat().st_size // 1024} KB, {len(frames)} frames)")
