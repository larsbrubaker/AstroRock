"""Fits the ship's sizes, paint zones, camera and light to its 32 pictures.

    python art/ship/fit_ship.py            writes art/ship/fit.json

`parts` describes the ship by some seventy numbers: the hull's width and
height at seven stations, and where the pods, guns, canopy, engines and the
four fins are. Starting from `START` it moves all of them together by least
squares, until the ship, drawn at the 32 headings in four flat colors, covers
what the pictures cover. Then, with the surfaces known, it finds the light
that best explains how each paint is shaded.

build_ship.py makes the real model from the numbers. Units and axes are
fit_camera.py's.
"""

import json
import os
import sys
import time
from multiprocessing import Pool

import numpy as np
from scipy.ndimage import gaussian_filter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
from fit_camera import project  # noqa: E402
from sprites import cells, palette, remap  # noqa: E402

STATIONS = [-10, -4, 2, 8, 13, 17]  # and the lip
START = dict(lip=21.0)
for k in range(7):
    START[f"hx{k}"] = [4.0, 4.0, 3.5, 3.4, 3.7, 4.0, 2.8][k]
    START[f"hz{k}"] = [4.0, 3.4, 3.4, 2.8, 3.1, 3.4, 1.7][k]
    START[f"hc{k}"] = [3.2, 3.6, 3.6, 3.0, 2.9, 2.9, 2.5][k]
START.update(podx=3.0, pody=16, podz=3.3, podrx=2.4, podry=3.8, podrz=1.4)
START.update(gunx=5.0, gunz=3.5, gun0=15.5, gun1=21.8, gunr=0.3)
START.update(cany=3.0, canz=6.0, canrx=2.4, canry=4.8, canrz=2.1)
START.update(engx=3.2, engz=3.4, engr=2.1, engrz=3.4, eng0=-15, eng1=-6.5)
# A fin, u(pper) or l(ower): the tip; the leading and trailing edge at the
# root (0) and the tip (1) and how far they bow; the slope of the cut corner.
START.update(utx=10.9, utz=12.1, ul0=0, ul1=-9.8, ulb=2.5, ut0=-11, ut1=-17.5, utb=-0.5, ucut=30)
START.update(ltx=10.9, ltz=-5.2, ll0=1.3, ll1=-9.5, llb=1.6, lt0=-11, lt1=-17.5, ltb=-0.5, lcut=30)
# Half a fin's thickness at the root and the tip.
START.update(fth=2.2, ftt=1.0)
# Where the hull turns red, and how much of a fin's tip is dark.
START.update(ym=-2.0, tip=3.5)
# The camera: elevation, off center by, and 1000 / distance.
START.update(E=45.5, cx=0.1, cy=0.0, K=8.0)

NAMES = list(START)
# What no picture shows, or hardly: the closed back of the hull and the mouth.
FIXED = {"hx0", "hz0", "hc0", "hz6", "hc6"}
STEP = dict.fromkeys(NAMES, 0.35)
STEP.update(E=0.8, K=0.8, tip=0.5, fth=0.15, ftt=0.15, gunr=0.12, ucut=3, lcut=3)

YELLOW, RED, GREY, DARK = 1, 2, 3, 4


def along(ys, vs, y):
    """A smooth curve through the hull's stations."""
    m = np.gradient(vs, ys)
    i = np.clip(np.searchsorted(ys, y) - 1, 0, len(ys) - 2)
    h = ys[i + 1] - ys[i]
    t = (y - ys[i]) / h
    ends = (2 * t**3 - 3 * t**2 + 1) * vs[i] + (3 * t**2 - 2 * t**3) * vs[i + 1]
    return ends + (t**3 - 2 * t**2 + t) * h * m[i] + (t**3 - t**2) * h * m[i + 1]


def parts(p):
    """The ship's surfaces: a grid of points and the paint of each."""
    out = []
    turn = np.linspace(0, 2 * np.pi, 65)

    def add(points, paint):
        out.append((points, np.broadcast_to(paint, points.shape[:2])))

    def lid(ring, paint):
        middle, s = ring.mean(0), np.linspace(0, 1, 14)[:, None, None]
        add(middle + (ring[None] - middle) * s, paint)

    def ellipsoid(center, radii, paint):
        a = np.linspace(0, np.pi, 34)[:, None]
        ring = np.broadcast_to(np.cos(a), (34, 65))
        unit = np.stack([np.sin(a) * np.cos(turn), ring, np.sin(a) * np.sin(turn)], -1)
        add(unit * radii + center, paint)

    def tube(x, z, rx, rz, y0, y1, paint):
        t = turn[::2]
        y = np.broadcast_to(np.linspace(y0, y1, 34)[:, None], (34, 33))
        points = np.stack([x + rx * np.cos(t) + 0 * y, y, z + rz * np.sin(t) + 0 * y], -1)
        add(points, paint)
        lid(points[0], paint)
        lid(points[-1], paint)

    ys, y = np.array([*STATIONS, p["lip"]], float), np.linspace(-10, p["lip"], 75)
    rx, rz, zc = (
        along(ys, np.array([p[f"{c}{k}"] for k in range(7)]), y)[:, None]
        for c in ("hx", "hz", "hc")
    )
    y = np.broadcast_to(y[:, None], (75, 65))
    hull = np.stack([rx * np.sin(turn), y, zc + rz * np.cos(turn)], -1)
    add(hull, np.where(y < p["ym"], RED, YELLOW))
    lid(hull[0], DARK)
    lid(hull[-1], DARK)
    ellipsoid((0, p["cany"], p["canz"]), (p["canrx"], p["canry"], p["canrz"]), GREY)
    for side in (-1, 1):
        pod = (side * p["podx"], p["pody"], p["podz"])
        ellipsoid(pod, (p["podrx"], p["podry"], p["podrz"]), YELLOW)
        tube(side * p["gunx"], p["gunz"], p["gunr"], p["gunr"], p["gun0"], p["gun1"], GREY)
        tube(side * p["engx"], p["engz"], p["engr"], p["engrz"], p["eng0"], p["eng1"], GREY)
        for f in "ul":
            fin(p, f, side, add)
    return out


def fin(p, f, side, add):
    s, w = np.linspace(0, 1, 40), np.linspace(0, 1, 44)
    bow = 4 * s * (1 - s)
    lead = p[f + "l0"] + (p[f + "l1"] - p[f + "l0"]) * s + p[f + "lb"] * bow
    trail = p[f + "t0"] + (p[f + "t1"] - p[f + "t0"]) * s + p[f + "tb"] * bow
    lead = np.minimum(lead, trail + 1 + (1 - s) * p[f + "cut"])
    root = np.array([side, 0, 3.2 + (1 if f == "u" else -1)])
    axis = np.array([side * p[f + "tx"], 0, p[f + "tz"]]) - root
    out = np.array([-axis[2], 0, axis[0]]) / np.linalg.norm(axis)
    points = root + s[:, None, None] * axis + np.zeros((40, 44, 3))
    points[..., 1] = trail[:, None] + (lead - trail)[:, None] * w
    half = (p["fth"] * (1 - s) + p["ftt"] * s)[:, None] * np.sqrt(4 * w * (1 - w))
    from_tip = np.hypot((1 - s[:, None]) * 13, points[..., 1] - trail[-1])
    for face in (-1, 1):
        add(points + face * half[..., None] * out, np.where(from_tip < p["tip"], DARK, RED))


# --- The pictures, and the ship drawn like them -----------------------------

HALF, FINE = 30, 3
SIDE = 2 * HALF
INDEX = cells("ship", HALF)
COLOR = palette()[remap("plrred")[INDEX]].astype(float)


def paints_seen():
    """Which paint each pixel of the pictures shows."""
    r, g, b = COLOR[..., 0], COLOR[..., 1], COLOR[..., 2]
    high, low = COLOR.max(-1), COLOR.min(-1)
    grey = (high - low < 0.35 * high) | (b >= r)
    seen = np.where(grey, GREY, np.where(g > 0.42 * r, YELLOW, RED))
    seen[high < 62] = DARK
    seen[INDEX == 0] = 0
    return seen


def layers(paint):
    return np.stack([paint > 0, paint == YELLOW, paint == RED, paint == GREY], -3).astype(np.float32)


def soften(picture):
    """So that a part that is a pixel off still pulls the right way."""
    return gaussian_filter(picture, (0, 0.7, 0.7))


SEEN = paints_seen()
WANTED = [soften(layers(s)) for s in SEEN]
WEIGHT = np.array([1.5, 0.8, 0.8, 0.8])[:, None, None]


def nearest(p, heading, points, fine):
    """For each pixel, which point shows there (-1 for none)."""
    x, y, near = project(points, heading, p["E"], p["K"] / 1000, p["cx"], p["cy"])
    side = SIDE * fine
    u = ((x + HALF + 0.5) * fine).astype(np.int32).clip(0, side - 1)
    v = ((y + HALF + 0.5) * fine).astype(np.int32).clip(0, side - 1)
    order, shown = np.argsort(near, kind="stable"), np.full(side * side, -1, np.int32)
    shown[(v * side + u)[order]] = order
    return shown.reshape(side, side)


def drawn(p, heading, points, paint):
    shown = nearest(p, heading, points, FINE)
    fine = layers(np.where(shown >= 0, paint[shown], 0))
    return fine.reshape(4, SIDE, FINE, SIDE, FINE).mean((2, 4))


def cloud(p):
    surfaces = parts(p)
    points = np.concatenate([g.reshape(-1, 3) for g, _ in surfaces]).astype(np.float32)
    return points, np.concatenate([m.ravel() for _, m in surfaces])


def difference(x):
    p = dict(zip(NAMES, x))
    points, paint = cloud(p)
    each = [
        ((soften(drawn(p, h, points, paint)) - WANTED[h]) * WEIGHT).ravel() for h in range(32)
    ]
    return np.concatenate(each).astype(np.float32)


def overlap(x):
    p = dict(zip(NAMES, x))
    points, paint = cloud(p)
    both = either = 0
    for h in range(32):
        a, b = drawn(p, h, points, paint)[0] > 0.45, INDEX[h] > 0
        both, either = both + (a & b).sum(), either + (a | b).sum()
    return both / either


def fit(pool, seconds=90):
    began = time.time()
    start, step = np.array([START[n] for n in NAMES], float), np.array([STEP[n] for n in NAMES])
    free = [k for k, n in enumerate(NAMES) if n not in FIXED]
    hold = 0.15  # a light pull back to the start, for what hardly shows

    def total(x, r):
        return float(r @ r) + hold * (((x - start) / step) ** 2).sum()

    x, r = start, difference(start)
    while time.time() - began < seconds:
        nudged = [x + sign * step * (np.arange(len(x)) == k) for k in free for sign in (1, -1)]
        d = np.stack(pool.map(difference, nudged, chunksize=4))
        d = (d[::2] - d[1::2]) / 2
        slope = d @ r + hold * ((x - start) / step)[free]
        curve = d @ d.T + hold * np.eye(len(free))
        tries = []
        for damping in (0.01, 0.1, 0.5, 3, 20):
            move = np.zeros(len(x))
            move[free] = -np.linalg.solve(curve + damping * np.diag(np.diag(curve)), slope)
            tries.append(x + step * move.clip(-2.5, 2.5))
        found = pool.map(difference, tries, chunksize=1)
        scores = [total(a, b) for a, b in zip(tries, found)]
        best = int(np.argmin(scores))
        if scores[best] > total(x, r) - 0.3:
            break
        x, r = tries[best], found[best]
        print(f"  {time.time() - began:3.0f} s  {scores[best]:.0f}", flush=True)
    return x


def light(p):
    """The direction toward the light that best explains each paint's shading,
    and how strong it is against the light from everywhere."""
    surfaces, normals = parts(p), []
    for g, _ in surfaces:
        n = np.cross(np.gradient(g, axis=0), np.gradient(g, axis=1))
        normals.append((n / np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-9)).reshape(-1, 3))
    points, paint = cloud(p)
    normals, e = np.concatenate(normals), np.radians(p["E"])
    toward_camera = np.array([0, -np.cos(e), np.sin(e)])
    seen = []
    for h in range(32):
        shown, a = nearest(p, h, points, 1), np.radians(h * 11.25)
        ok = (shown >= 0) & (INDEX[h] > 0)
        ok[ok] = paint[shown[ok]] == SEEN[h][ok]
        n = normals[shown[ok]]
        n = np.stack([n[:, 0] * np.cos(a) + n[:, 1] * np.sin(a), n[:, 1] * np.cos(a) - n[:, 0] * np.sin(a), n[:, 2]], 1)
        n *= np.where(n @ toward_camera < 0, -1, 1)[:, None]
        bright = (COLOR[h][ok].max(-1) / 255) ** 2.2
        seen.append(np.column_stack([n, bright, paint[shown[ok]]]))
    seen = np.concatenate(seen)
    for name, which in (("yellow", YELLOW), ("red", RED), ("grey", GREY)):
        n, bright = seen[seen[:, 4] == which][:, :3], seen[seen[:, 4] == which][:, 3]
        best = (np.inf,)
        for azimuth in range(-180, 180, 5):
            for up in range(5, 90, 5):
                a, b = np.radians(azimuth), np.radians(up)
                sun = np.array([np.sin(a) * np.cos(b), np.cos(a) * np.cos(b), np.sin(b)])
                x = np.column_stack([np.maximum(n @ sun, 0), np.ones(len(n))])
                (direct, ambient), left, *_ = np.linalg.lstsq(x, bright, rcond=None)
                best = min(best, (left[0], azimuth, up, direct, ambient))
        _, azimuth, up, direct, ambient = best
        print(f"  {name:6}  {azimuth:4d} degrees from up the screen, {up:2d} above the horizon, sun {direct:.2f}, ambient {ambient:.2f}")


def main():
    with Pool(6) as pool:
        x = fit(pool)
    p = {n: round(float(v), 3) for n, v in zip(NAMES, x)}
    with open(os.path.join(HERE, "fit.json"), "w") as f:
        json.dump(p, f, indent=1)
        f.write("\n")
    print(f"silhouettes overlap {overlap(x):.1%}; camera {p['E']:.1f} degrees up, {1000 / p['K']:.0f} away")
    print("light:")
    light(p)


if __name__ == "__main__":
    main()
