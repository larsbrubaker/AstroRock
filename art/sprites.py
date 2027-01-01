"""The 1997 pictures, as the fitting tools here read them.

These tools need numpy, scipy and pillow (`pip install numpy scipy pillow`).
"""

import json
import os

import numpy as np
from PIL import Image

ASSETS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets")


def palette():
    with open(os.path.join(ASSETS, "palettes", "game.pal"), "rb") as f:
        return np.frombuffer(f.read(768), np.uint8).reshape(256, 3)


def remap(name):
    """A recolor table, such as plrred: what the game makes of each index."""
    with open(os.path.join(ASSETS, "palettes", name + ".pal"), "rb") as f:
        return np.frombuffer(f.read(256), np.uint8)


def cells(name, half):
    """Every picture of a sheet as palette indexes, [picture, y, x], each in a
    square of 2 * `half` with its hotspot's pixel at [half, half]."""
    with open(os.path.join(ASSETS, "sprites", name + ".json")) as f:
        sheet = json.load(f)
    art = np.array(Image.open(os.path.join(ASSETS, "sprites", name + ".png")))
    out = np.zeros((len(sheet["frames"]), 2 * half, 2 * half), np.uint8)
    for i, f in enumerate(sheet["frames"]):
        top, left = half - f["hot_y"], half - f["hot_x"]
        out[i, top : top + f["h"], left : left + f["w"]] = art[
            f["y"] : f["y"] + f["h"], f["x"] : f["x"] + f["w"]
        ]
    return out
