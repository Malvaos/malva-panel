#!/usr/bin/env python3
"""Renders the design previews to PNG files.

    tools/render_all.py                      every scene to docs/screenshots/<theme>-<scene>.png
    tools/render_all.py OUT_DIR              ... somewhere else
    tools/render_all.py --only Search        only the scenes whose name contains "Search"
    tools/render_all.py --scale 2 --jobs 4   the resolution (default 1.5) and parallelism

It regenerates preview/sample.slint and preview/preview.slint first, then photographs each scene with
slint-viewer under Xvfb (see tools/shot.sh). Needs slint-viewer 1.18 and xvfb-run. Every picture is
then recompressed without changing a pixel when Pillow is installed.
"""
import argparse
import os
import pathlib
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

ROOT = pathlib.Path(__file__).resolve().parent.parent


def kebab(name):
    return re.sub(r"([a-z0-9])([A-Z])", r"\1-\2", name).lower()


def shrink(path):
    """Lossless: drop an alpha channel that is fully opaque, recompress. Does nothing without Pillow."""
    try:
        from PIL import Image
    except ImportError:
        return
    im = Image.open(path)
    im.load()
    if im.mode == "RGBA" and im.getchannel("A").getextrema() == (255, 255):
        im = im.convert("RGB")
    im.save(path, "PNG", optimize=True, compress_level=9)


def one(args):
    name, out, scale = args
    theme = "dark" if name.endswith("Dark") else "light"
    base = name[:-4] if theme == "dark" else name[:-5]
    target = out / f"{theme}-{kebab(base)}.png"
    env = dict(os.environ, SLINT_SCALE_FACTOR=str(scale))
    r = subprocess.run([str(ROOT / "tools" / "shot.sh"), str(ROOT / "preview" / "preview.slint"), name,
                        str(target), "1600x1200"], env=env, capture_output=True, text=True)
    if r.returncode != 0 or not target.exists():
        return name, r.stderr.strip()[-400:] or r.stdout.strip()[-400:] or "no image"
    shrink(target)
    return name, None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out", nargs="?", default=str(ROOT / "docs" / "screenshots"))
    ap.add_argument("--only", default="")
    ap.add_argument("--scale", type=float, default=1.5)
    ap.add_argument("--jobs", type=int, default=6)
    a = ap.parse_args()
    out = pathlib.Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    subprocess.run([sys.executable, str(ROOT / "tools" / "gen_preview.py")], check=True, stdout=subprocess.DEVNULL)
    names = [n for n in (ROOT / "preview" / "scenes.txt").read_text().split() if a.only in n]
    bad = 0
    with ThreadPoolExecutor(a.jobs) as pool:
        for name, err in pool.map(one, [(n, out, a.scale) for n in names]):
            if err:
                bad += 1
                print("FAILED", name, err)
    print(f"{len(names) - bad} of {len(names)} scenes rendered into {out}")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
