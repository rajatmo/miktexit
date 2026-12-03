"""Builds the icon files from icon.tex.

    python installer/icon/build.py

Needs pdflatex with TikZ, pdftocairo (both come with MiKTeX and TeX Live)
and Python with Pillow. The results are checked in, so this only has to
run when icon.tex changes:

    installer/icon/miktexit.svg         the icon as a vector drawing
    installer/miktexit.ico              for miktexit.exe and the MSI
    installer/appimage/miktexit.png     256 px: for the AppImage and the Linux menu,
                                        and built into the program for its window
"""

import shutil
import subprocess
import tempfile
from pathlib import Path

from PIL import Image

here = Path(__file__).resolve().parent
root = here.parent.parent


def run(*command, cwd):
    subprocess.run(command, cwd=cwd, check=True, stdout=subprocess.DEVNULL)


with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    shutil.copy(here / "icon.tex", work)
    run("pdflatex", "-interaction=nonstopmode", "-halt-on-error", "icon.tex", cwd=work)
    run("pdftocairo", "-svg", "icon.pdf", "icon.svg", cwd=work)
    # 1024 px across the 512 bp page, corners transparent.
    run("pdftocairo", "-png", "-transp", "-singlefile", "-r", "144", "icon.pdf", "icon", cwd=work)

    shutil.copy(work / "icon.svg", here / "miktexit.svg")
    master = Image.open(work / "icon.png").convert("RGBA")
    assert master.size == (1024, 1024), master.size

    master.save(root / "installer" / "miktexit.ico", sizes=[(s, s) for s in (16, 20, 24, 32, 40, 48, 64, 128, 256)])
    master.resize((256, 256), Image.LANCZOS).save(root / "installer" / "appimage" / "miktexit.png", optimize=True)

print("Icon files written")
