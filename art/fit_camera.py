"""Works out the camera a sheet of 32 headings was rendered with.

    python art/fit_camera.py [ship]

It needs no model. For a guess at the camera it keeps the points of space that
fall inside the silhouette at every heading (the visual hull) and draws them
back. Only the right camera leaves enough of them to fill the silhouettes
again, so the best guess is the one whose hull overlaps them most.

Space is in pixels: X right, Y up the screen at heading 0, Z toward the
ceiling, the origin under the hotspot. The camera looks at the origin from
`elevation` degrees above the horizon and `distance` away (no perspective is
an infinite distance). For the ship: 45 degrees and 125 to 136 pixels, 95.6%
overlap, against 91.5% for the best camera without perspective. Silhouettes
trade the distance against where the picture's center is; ship/fit_ship.py,
which also knows the parts, settles on 125.
"""

import sys
from multiprocessing import Pool

import numpy as np

from sprites import cells

HALF = 48
SIDE = 2 * HALF


def project(points, heading, elevation, per_distance, cx, cy):
    """Screen x and y (down) from the hotspot, and nearness to the camera."""
    e, a = np.radians(elevation), np.radians(heading * 11.25)
    x = points[:, 0] * np.cos(a) + points[:, 1] * np.sin(a)
    y = points[:, 1] * np.cos(a) - points[:, 0] * np.sin(a)
    near = points[:, 2] * np.sin(e) - y * np.cos(e)
    lens = 1 / (1 - near * per_distance)
    return x * lens + cx, cy - (y * np.sin(e) + points[:, 2] * np.cos(e)) * lens, near


def grid(step=0.6):
    flat, tall = np.arange(-26, 26, step), np.arange(-20, 20, step)
    axes = np.meshgrid(flat, flat, tall, indexing="ij")
    return np.stack([a.ravel() for a in axes], 1).astype(np.float32)


def overlap(camera):
    elevation, per_distance, cx, cy = camera[0], camera[1] / 1000, camera[2], camera[3]
    missed, at = np.zeros(len(POINTS), np.int8), []
    for heading, mask in enumerate(MASKS):
        x, y, _ = project(POINTS, heading, elevation, per_distance, cx, cy)
        u = np.floor(x + HALF + 0.5).astype(np.int32).clip(0, SIDE - 1)
        v = np.floor(y + HALF + 0.5).astype(np.int32).clip(0, SIDE - 1)
        at.append(v * SIDE + u)
        missed += ~mask[at[-1]]
    # One miss is let pass: thin parts dropped pixels in the 1997 render.
    kept, both, either = missed <= 1, 0, 0
    for mask, where in zip(MASKS, at):
        drawn = np.zeros(SIDE * SIDE, bool)
        drawn[where[kept]] = True
        both += (drawn & mask).sum()
        either += (drawn | mask).sum()
    return both / either


NAME = sys.argv[1] if len(sys.argv) > 1 else "ship"
MASKS = [c.ravel() > 0 for c in cells(NAME, HALF)]
POINTS = grid()


def main():
    rng = np.random.default_rng(1)
    with Pool(6) as pool:
        flat = [[e, 0.0, 0.0, 0.0] for e in range(30, 90, 5)]
        found = pool.map(overlap, flat)
        print("without perspective:")
        for camera, score in zip(flat, found):
            print(f"  {camera[0]:3d} degrees  {score:.3f}")
        middle = np.array(flat[int(np.argmax(found))], float)
        middle[1], spread = 5.0, np.array([2.0, 3.0, 0.3, 1.5])
        # Guess about the best ones so far, closer and closer.
        for _ in range(8):
            guesses = middle + spread * rng.standard_normal((36, 4))
            scores = np.array(pool.map(overlap, guesses))
            best = np.argsort(-scores)[:8]
            middle, spread = guesses[best].mean(0), guesses[best].std(0) + 1e-3
        print(
            f"with it: elevation {middle[0]:.1f}, distance {1000 / middle[1]:.0f}, "
            f"off center by ({middle[2]:.2f}, {middle[3]:.2f}), overlap {scores.max():.3f}"
        )


if __name__ == "__main__":
    main()
