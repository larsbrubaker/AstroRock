"""Bake the HD explosion texture offline with clang++, NumPy and Pillow."""
from pathlib import Path
import subprocess
import tempfile

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
SIDE = 168  # 12 x 12 frames fit within the 2048 texture limit.


def bake():
    atlas = Image.new("RGB", (12 * SIDE, 12 * SIDE))
    with tempfile.TemporaryDirectory() as tmp:
        exe = Path(tmp) / "pyro"
        subprocess.run(["clang++", "-std=c++17", "-O3", "-ffast-math",
                        HERE / "pyro.cpp", "-o", exe], check=True)
        for variant, seed in enumerate((107, 327, 713)):
            data = subprocess.check_output([exe, str(seed)])
            frames = np.frombuffer(data, np.uint8).reshape(48, 256, 256, 3)
            for index, pixels in enumerate(frames):
                frame = Image.fromarray(pixels).resize((SIDE, SIDE), Image.Resampling.LANCZOS)
                atlas.paste(frame, ((index % 12) * SIDE, (variant * 4 + index // 12) * SIDE))
    atlas.save(HERE.parents[1] / "assets/models/pyro.png")


if __name__ == "__main__":
    bake()
