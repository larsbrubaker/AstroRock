"""Recovers the 1997 rocks' shapes from their pictures.

    python art/rocks/fit_rocks.py            writes art/rocks/*.npz and
                                             assets/models/rocks.json

Each sheet is one rock in a full turn. Nothing else is known, so, in order:

1. The axis it turns about, and how far off center each picture was cropped.
   As in fit_camera.py, only the right answer leaves points of space that are
   inside every silhouette and fill them again. All three rocks turn about one
   axis. Silhouettes cannot tell it from its mirror image in the screen; the
   light can.
2. The surface, as a distance from the middle in every direction. It starts
   from those points, and least squares then moves it until it is shaded as
   the pictures are and ends where they do, with the light fitted beside it.

3. The size and the sway with which the surface, seen without a lens, covers
   the pictures best: the game draws every rock on the screen in one flat view.

Space is in pixels of the 640x480 screen: X right, Y up, Z to the viewer. The
camera is the ship's: with its lens, marks on the surface move from picture to
picture as they should, and with none they fall behind by a tenth.
"""

import json
import os
import sys
import time
from multiprocessing import Pool

import numpy as np
from scipy.optimize import minimize
from scipy.ndimage import (
    binary_closing,
    distance_transform_edt,
    gaussian_filter,
    map_coordinates,
    maximum_filter,
)
from scipy.sparse import coo_matrix, diags, identity
from scipy.sparse.linalg import spsolve

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
from sprites import cells, palette  # noqa: E402

# Each sheet, and how finely its surface is divided (times four each).
ROCKS = {"astb": 5, "astm": 5, "asts": 4}
HALF = 40
SIDE = 2 * HALF
# The lens the ship was seen through too (fit_camera.py): 1 over the distance.
LENS = 0.008
# How much the surface resists bending, in the end.
FIRM = 0.06


def about(axis, angle):
    """The turn about a unit axis."""
    x, y, z = axis
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * k @ k


def direction(tilt, around):
    return np.array(
        [np.sin(tilt) * np.cos(around), np.sin(tilt) * np.sin(around), np.cos(tilt)]
    )


def turns(axis, count):
    return [about(axis, 2 * np.pi * i / count) for i in range(count)]


# --- The axis ---------------------------------------------------------------


def inside_all(name, axis, rounds=12):
    """How well the points inside every silhouette fill them, those points, and
    the offset of each picture, found by sliding it over what they draw."""
    masks = MASKS[name]
    count = len(masks)
    radius = np.sqrt(masks.sum((1, 2)).max() / np.pi) * 1.5
    line = np.arange(-radius, radius, radius / 18)
    points = np.stack([a.ravel() for a in np.meshgrid(line, line, line, indexing="ij")], 1)
    points = points[(points**2).sum(1) < radius**2].astype(np.float32)
    seen = [points @ r.T.astype(np.float32) for r in turns(axis, count)]
    seen = [q[:, :2] / (1 - q[:, 2:] * LENS) for q in seen]
    offsets = np.zeros((count, 2))
    spectra = np.fft.rfft2(masks.astype(np.float32))
    for turn in range(rounds):
        last = turn == rounds - 1
        missed, at = np.zeros(len(points), np.int16), []
        for i, q in enumerate(seen):
            u = (q[:, 0] + offsets[i, 0] + HALF + 0.5).astype(int).clip(0, SIDE - 1)
            v = (HALF + 0.5 - q[:, 1] + offsets[i, 1]).astype(int).clip(0, SIDE - 1)
            at.append(v * SIDE + u)
            missed += ~masks[i].ravel()[at[-1]]
        allowed = 1 if last else max(1, int(count * 0.12 * (1 - turn / rounds)))
        kept, both, either = missed <= allowed, 0, 0
        for i, mask in enumerate(masks):
            drawn = np.zeros(SIDE * SIDE, bool)
            drawn[at[i][kept]] = True
            drawn = binary_closing(drawn.reshape(SIDE, SIDE), np.ones((3, 3)))
            both += (drawn & mask).sum()
            either += (drawn | mask).sum()
            if not last:
                match = np.fft.irfft2(
                    spectra[i] * np.conj(np.fft.rfft2(drawn.astype(np.float32))), s=(SIDE, SIDE)
                )
                near = np.roll(match, (3, 3), (0, 1))[:7, :7]
                down, right = np.unravel_index(near.argmax(), near.shape)
                offsets[i] += 0.7 * np.array([right - 3, down - 3])
    return both / either, points[kept], offsets


def axis_score(angles):
    return sum(inside_all(name, direction(*angles))[0] for name in ROCKS) / len(ROCKS)


def find_axis(pool):
    rng = np.random.default_rng(1)
    middle, spread = np.radians([128.0, 32.0]), np.radians([14.0, 14.0])
    for _ in range(5):
        guesses = middle + spread * rng.standard_normal((32, 2))
        scores = np.array(pool.map(axis_score, guesses))
        best = np.argsort(-scores)[:7]
        middle, spread = guesses[best].mean(0), guesses[best].std(0) + 1e-3
    print(f"axis {np.degrees(middle).round(1)}, overlap {scores.max():.3f}")
    return direction(*middle)


# --- The surface ------------------------------------------------------------


def sphere(level):
    """Points evenly over a unit sphere, and the triangles between them."""
    g = (1 + 5**0.5) / 2
    points = [(-1, g, 0), (1, g, 0), (-1, -g, 0), (1, -g, 0), (0, -1, g), (0, 1, g)]
    points += [(0, -1, -g), (0, 1, -g), (g, 0, -1), (g, 0, 1), (-g, 0, -1), (-g, 0, 1)]
    points = [np.array(p) / np.linalg.norm(p) for p in points]
    faces = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4)]
    faces += [(11, 10, 2), (10, 7, 6), (7, 1, 8), (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8)]
    faces += [(3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1)]
    for _ in range(level):
        halves, finer = {}, []

        def half(a, b):
            key = (min(a, b), max(a, b))
            if key not in halves:
                p = points[a] + points[b]
                points.append(p / np.linalg.norm(p))
                halves[key] = len(points) - 1
            return halves[key]

        for a, b, c in faces:
            ab, bc, ca = half(a, b), half(b, c), half(c, a)
            finer += [(a, ab, ca), (b, bc, ab), (c, ca, bc), (ab, bc, ca)]
        faces = finer
    return np.array(points), np.array(faces)


def light_of(name):
    """The pictures in linear light, a little smoothed: they are dithered."""
    shade = palette()[cells(name, HALF)].astype(float) @ [0.2126, 0.7152, 0.0722]
    masks = MASKS[name]
    out = []
    for lit, mask in zip((shade / 255) ** 2.2, masks):
        weight = gaussian_filter(mask.astype(float), 0.7)
        out.append(gaussian_filter(lit * mask, 0.7) / np.maximum(weight, 1e-3))
    return np.array(out)


def fit_surface(job):
    name, axis, rounds = job
    overlap, points, offsets = inside_all(name, axis)
    masks, pictures = MASKS[name], light_of(name)
    count = len(masks)
    spins = turns(axis, count)
    ways, faces = sphere(ROCKS[name])
    total = len(ways)
    # About the middle of it, which then wobbles about the axis.
    middle = points.mean(0)
    offs = np.array([o + [(r @ middle)[0], -(r @ middle)[1]] for o, r in zip(offsets, spins)])
    points = points - middle
    far = np.linalg.norm(points, axis=1)
    near = ((points / np.maximum(far, 1e-6)[:, None]) @ ways.T) > 0.985
    radius = np.where(near, far[:, None], 0).max(0)

    a, b, c = faces.T
    edges = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    joined = coo_matrix((np.ones(len(edges)), edges.T), (total, total)).tocsr()
    joined = ((joined + joined.T) > 0).astype(float)
    bend = identity(total) - diags(1 / np.asarray(joined.sum(1)).ravel()) @ joined
    for _ in range(4):
        radius = radius - 0.5 * (bend @ radius)
    # About the axis' ends no picture sees much, and never from a new side.
    ends = np.interp(np.abs(ways @ axis), [0.55, 0.9], [1, 40])
    stiff = (bend.T @ diags(ends) @ bend).tocsr()
    outside = [distance_transform_edt(~m) - distance_transform_edt(m) for m in masks]
    outside = [np.where(d > 0, d - 0.5, d + 0.5) for d in outside]

    light = None
    for turn in range(rounds):
        # The surface's normals, and how each moves with the distances.
        p = ways * radius[:, None]
        cross = np.cross(p[b] - p[a], p[c] - p[a])
        summed = np.zeros((total, 3))
        for corner in (a, b, c):
            np.add.at(summed, corner, cross)
        size = np.linalg.norm(summed, axis=1)
        normal = summed / size[:, None]
        parts = [
            (a, np.cross(ways[a], p[b] - p[c])),
            (b, np.cross(ways[b], p[c] - p[a])),
            (c, np.cross(ways[c], p[a] - p[b])),
        ]
        rows = np.concatenate([corner for corner in (a, b, c) for _ in parts])
        cols = np.concatenate([moved for _ in range(3) for moved, _ in parts])
        slopes = [
            coo_matrix(
                (np.concatenate([d[:, k] for _ in range(3) for _, d in parts]), (rows, cols)),
                (total, total),
            ).tocsr()
            for k in range(3)
        ]

        views = []
        for i, r in enumerate(spins):
            q, n = p @ r.T, normal @ r.T
            wide = 1 / (1 - q[:, 2] * LENS)
            u, v = q[:, 0] * wide + offs[i, 0] + HALF, HALF - q[:, 1] * wide + offs[i, 1]
            deep = np.full((SIDE, SIDE), -1e3)
            at = (np.rint(v).astype(int).clip(0, SIDE - 1), np.rint(u).astype(int).clip(0, SIDE - 1))
            np.maximum.at(deep, at, q[:, 2])
            open_ = (n[:, 2] > 0.25) & (q[:, 2] > maximum_filter(deep, 3)[at] - 3)
            open_ &= map_coordinates(outside[i], [v, u], order=1) < -1
            views.append((r, n, u, v, open_))

        # The light that best explains the shading: I = ambient + sun * (n . L).
        lit = np.concatenate(
            [map_coordinates(im, [v[o], u[o]], order=1) for im, (_, _, u, v, o) in zip(pictures, views)]
        )
        facing = np.concatenate([n[o] for _, n, _, _, o in views])
        if light is None:
            light = np.array([-0.5, 0.5, 0.7, 0.03])
            light[:3] *= np.percentile(lit, 95)
        for _ in range(6):
            on = facing @ light[:3] > 0
            basis = np.concatenate([facing * on[:, None], np.ones((len(facing), 1))], 1)
            light = np.linalg.lstsq(basis, lit, rcond=None)[0]
        sun = np.linalg.norm(light[:3])
        wrong = lit - np.maximum(facing @ light[:3], 0) - light[3]
        explained = 1 - wrong.var() / lit.var()

        # One step of least squares, for the distances and the offsets.
        normal_matrix = coo_matrix((total, total)).tocsr()
        right = np.zeros(total)
        for i, (r, n, u, v, open_) in enumerate(views):
            image, moves = pictures[i], ways @ r.T
            q = p @ r.T
            wide = 1 / (1 - q[:, 2:] * LENS)
            moves = moves * wide + q * wide**2 * LENS * moves[:, 2:]
            target = map_coordinates(image, [v, u], order=1)
            grad_v, grad_u = np.gradient(image)
            slide = map_coordinates(grad_u, [v, u], order=1) * moves[:, 0]
            slide -= map_coordinates(grad_v, [v, u], order=1) * moves[:, 1]
            to_sun = light[:3] @ r
            cosine = n @ light[:3]
            on = open_ & (cosine > 0)
            pull = (to_sun - normal * (normal @ to_sun)[:, None]) / size[:, None]
            jac = sum(diags(pull[:, k] * on) @ slopes[k] for k in range(3))
            jac = (jac - diags(slide * open_)) / sun
            miss = (target - np.maximum(cosine, 0) - light[3]) * open_ / sun
            # Dither and little chips are not the surface: weigh them down.
            weight = 1 / (1 + (miss / 0.6) ** 2)
            normal_matrix = normal_matrix + jac.T @ diags(weight) @ jac
            right += jac.T @ (weight * miss)
            # The rim belongs on the silhouette's edge, and nothing outside it.
            gap = map_coordinates(outside[i], [v, u], order=1)
            gv, gu = np.gradient(outside[i])
            steer = map_coordinates(gu, [v, u], order=1) * moves[:, 0]
            steer -= map_coordinates(gv, [v, u], order=1) * moves[:, 1]
            held = np.where((np.abs(n[:, 2]) < 0.12) & (gap > -2.5), 0.15, 0) + (gap > 0) * 0.3
            normal_matrix = normal_matrix + diags(held * steer**2)
            right -= held * steer * gap
            # Slide the picture to where its own shading agrees.
            if turn > 3:
                slopes_uv = np.stack(
                    [map_coordinates(grad_u, [v, u], order=1), map_coordinates(grad_v, [v, u], order=1)], 1
                )[open_]
                pull2 = slopes_uv.T * weight[open_]
                step = np.linalg.lstsq(pull2 @ slopes_uv, -pull2 @ (miss[open_] * sun), rcond=None)[0]
                offs[i] += 0.5 * step.clip(-0.6, 0.6)
            edge = held > 0
            if 1 < turn < rounds // 2 and edge.sum() > 8:
                push = np.stack(
                    [map_coordinates(gu, [v, u], order=1), map_coordinates(gv, [v, u], order=1)], 1
                )[edge]
                step = np.linalg.lstsq(push, -gap[edge], rcond=None)[0]
                offs[i] += 0.3 * step.clip(-1, 1)
        firm = np.interp(turn, [0, rounds * 0.4, rounds * 0.8], [1.5, 0.6, FIRM])
        matrix = normal_matrix + firm * stiff + 0.02 * identity(total)
        step = spsolve(matrix.tocsc(), right - firm * (stiff @ radius))
        radius = (radius + 0.6 * step.clip(-1.5, 1.5)).clip(2, 45)

    drawn = [draw(ways * radius[:, None] @ r.T, faces, o) for r, o in zip(spins, offs)]
    both = sum((d & m).sum() for d, m in zip(drawn, masks))
    fills = both / sum((d | m).sum() for d, m in zip(drawn, masks))
    return dict(
        name=name, axis=axis, ways=ways, faces=faces, radius=radius, offsets=offs, light=light,
        hull=overlap, explained=explained, overlap=fills,
    )  # fmt: skip


def sway(values, count):
    """Each picture's offset: a middle, and a circle around it."""
    t = 2 * np.pi * np.arange(count) / count
    waves = np.stack([np.ones(count), np.cos(t), np.sin(t)], 1)
    return waves @ np.reshape(values, (3, 2))


def flatten(found):
    masks, spins = MASKS[found["name"]], turns(found["axis"], len(found["offsets"]))
    points = found["ways"] * found["radius"][:, None]
    count = len(masks)

    def covers(x, step=1):
        at, both, either = sway(x[:6], count), 0, 0
        for i in range(0, count, step):
            drawn = draw(points * x[6] @ spins[i].T, found["faces"], at[i], 0.0)
            both += (drawn & masks[i]).sum()
            either += (drawn | masks[i]).sum()
        return both / either

    t = 2 * np.pi * np.arange(count) / count
    waves = np.stack([np.ones(count), np.cos(t), np.sin(t)], 1)
    first = np.append(np.linalg.lstsq(waves, found["offsets"], rcond=None)[0].ravel(), 1.04)
    around = first + np.vstack([np.zeros(7), np.diag([1.0] * 6 + [0.03])])
    options = dict(maxfev=200, initial_simplex=around)
    best = minimize(lambda x: -covers(x, 5), first, method="Nelder-Mead", options=options).x
    return dict(found, sway=best[:6], scale=best[6], flat=covers(best))


def draw(q, faces, offset, lens=LENS):
    """The silhouette of a surface."""
    from PIL import Image, ImageDraw

    big = 4
    image = Image.new("1", (SIDE * big, SIDE * big))
    pen = ImageDraw.Draw(image)
    q = q / (1 - q[:, 2:] * lens)
    u = (q[:, 0] + offset[0] + HALF + 0.5) * big
    v = (HALF + 0.5 - q[:, 1] + offset[1]) * big
    for f in faces:
        pen.polygon([(u[k], v[k]) for k in f], fill=1)
    fine = np.array(image).reshape(SIDE, big, SIDE, big)
    return fine.mean((1, 3)) > 0.5


MASKS = {name: cells(name, HALF) > 0 for name in ROCKS}


def main():
    start = time.time()
    with Pool(8) as pool:
        axis = find_axis(pool)
        # A mirror in the screen turns the axis' depth over and the spin round.
        mirror = np.array([-axis[0], -axis[1], axis[2]])
        jobs = [(name, way, 30) for name in ROCKS for way in (axis, mirror)]
        found = pool.map(fit_surface, jobs, chunksize=1)
        for f in found:
            print(
                f"{f['name']} axis {f['axis'].round(3)}: silhouettes {f['overlap']:.3f} "
                f"(points {f['hull']:.3f}), shading explained {f['explained']:.3f}, "
                f"light {f['light'].round(3)}"
            )
        which = max((0, 1), key=lambda k: sum(f["explained"] for f in found[k::2]))
        found = pool.map(flatten, found[which::2], chunksize=1)
    fit = {}
    for f in found:
        print(f"{f['name']} in a flat view: silhouettes {f['flat']:.3f}")
        # Row by row: the middle of its sway, then what goes with the cosine
        # and the sine of how far it has turned. Right and down.
        fit[f["name"]] = dict(
            pictures=len(f["offsets"]),
            axis=f["axis"].round(4).tolist(),
            sway=f["sway"].round(3).reshape(3, 2).tolist(),
            light=f["light"].round(4).tolist(),
        )
        np.savez_compressed(
            os.path.join(HERE, f["name"] + ".npz"),
            points=(f["ways"] * f["radius"][:, None] * f["scale"]).astype(np.float32),
            faces=f["faces"].astype(np.int32),
        )
    with open(os.path.join(HERE, "..", "..", "assets", "models", "rocks.json"), "w") as out:
        json.dump(fit, out, indent=1)
    print(f"{time.time() - start:.0f} s")


if __name__ == "__main__":
    main()
