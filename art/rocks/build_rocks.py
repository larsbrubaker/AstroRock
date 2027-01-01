"""Builds the HD rocks, assets/models/ast*.glb, from art/rocks/*.npz.

    Blender -b --factory-startup -P art/rocks/build_rocks.py [-- NAME ...]

fit_rocks.py recovered each rock's shape from its 1997 pictures, as fine as a
pixel of them. This adds what is finer: lumps and cracks of the size the
pictures hint at, pits, grit, and the stone's color, all sculpted into a dense
mesh and baked onto a light one as a color, a normal and an occlusion picture.

Axes and units are fit_rocks.py's: X right, Y up the screen, Z to the viewer,
in pixels of the 640x480 screen, and the origin is what the rock turns about.
"""

import math
import os
import sys

import bpy
import numpy as np
from mathutils import Vector, noise

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "..", "assets", "models")
ARGS = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []

# Each rock's picture size, how many times its light mesh is four times coarser
# than the fitted one, its pits, and how large its lumps are, in pixels.
ROCKS = {
    "astb": dict(size=1024, coarser=0, pits=26, lump=9.0, seed=3),
    "astm": dict(size=512, coarser=1, pits=16, lump=7.0, seed=11),
    "asts": dict(size=512, coarser=0, pits=9, lump=5.0, seed=23),
}

# Stone, in linear light: in the hollows, in the open, and on the edges.
HOLLOW = (0.075, 0.053, 0.015)
STONE = (0.262, 0.205, 0.074)
EDGE = (0.42, 0.345, 0.15)
GREY = (0.20, 0.172, 0.09)


def split(points, faces):
    """Every triangle into four, with the new points on the old edges."""
    edges = np.sort(np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), 1)
    unique, which = np.unique(edges, axis=0, return_inverse=True)
    which = which.reshape(3, -1) + len(points)
    a, b, c = faces.T
    ab, bc, ca = which
    points = np.concatenate([points, points[unique].mean(1)])
    faces = np.concatenate(
        [np.stack(t, 1) for t in ((a, ab, ca), (b, bc, ab), (c, ca, bc), (ab, bc, ca))]
    )
    return points, faces


def normals(points, faces):
    a, b, c = faces.T
    cross = np.cross(points[b] - points[a], points[c] - points[a])
    out = np.zeros_like(points)
    for corner in (a, b, c):
        np.add.at(out, corner, cross)
    return out / np.linalg.norm(out, axis=1)[:, None]


def relax(values, faces, rounds):
    """Each value moved halfway to the middle of its neighbors'."""
    i = np.concatenate([faces[:, k] for k in (0, 1, 2, 1, 2, 0)])
    j = np.concatenate([faces[:, k] for k in (1, 2, 0, 0, 1, 2)])
    count = np.bincount(i, minlength=len(values)).astype(float)
    for _ in range(rounds):
        summed = np.zeros_like(values)
        np.add.at(summed, i, values[j])
        mean = summed / (count[:, None] if values.ndim > 1 else count)
        values = 0.5 * values + 0.5 * mean
    return values


def field(points, size, kind, octaves, seed):
    """Noise over the points, about -1 to 1."""
    shift = Vector((seed * 7.1, seed * 3.7, seed * 1.3))
    out = np.empty(len(points))
    for i, p in enumerate(points):
        at = Vector(p) / size + shift
        if kind == "ridged":
            out[i] = noise.ridged_multi_fractal(at, 0.9, 2.1, octaves, 1.0, 2.0) - 1.2
        else:
            out[i] = noise.fractal(at, 0.8, 2.1, octaves) * 1.3
    return out


def sculpt(points, faces, spec):
    """The dense mesh: the recovered shape with everything finer on it."""
    rng = np.random.default_rng(spec["seed"])
    # The pictures blur the folds they show, so what was recovered is shallow.
    # What is as fine as their pixels is mostly their dither: that goes.
    clean = relax(points, faces, 6)
    points = clean + 0.45 * (clean - relax(clean, faces, 60))
    while len(points) < 160_000:
        points, faces = split(points, faces)
        points = relax(points, faces, 1)
    lump, out = spec["lump"], normals(points, faces)
    # Rounded lumps of two sizes with creases between them, pushed about so
    # that they run together into folds.
    push = [field(points, lump * 1.5, "fractal", 2, spec["seed"] + k) for k in (7, 8, 9)]
    bent = points + lump * 0.22 * np.stack(push, 1)
    height = np.zeros(len(points))
    for size, deep, seed in ((lump, 0.14, 1), (lump * 0.45, 0.10, 4), (lump * 0.2, 0.05, 6)):
        fold = np.abs(field(bent, size, "fractal", 1, spec["seed"] + seed)).clip(0, 1)
        height += deep * size * (np.sqrt(fold + 0.01) - 0.55) * 1.6
    # Pits: a bowl, and the rim it threw up.
    ragged = 1 + 0.35 * field(points, lump * 0.25, "fractal", 2, spec["seed"] + 10)
    for _ in range(spec["pits"]):
        center = points[rng.integers(len(points))]
        radius = lump * rng.uniform(0.10, 0.2) * (1 + 1.6 * rng.random() ** 5)
        away = np.linalg.norm(points - center, axis=1) / radius * ragged
        bowl = np.where(away < 1, away**2 - 1, 0) * 0.38
        rim = 0.07 * np.exp(-(((away - 1.05) / 0.28) ** 2))
        height += (bowl + rim) * radius
    points = points + out * height[:, None]
    # Broken stone over it all, finer and finer.
    out = normals(points, faces)
    grit = 0.12 * field(points, 1.5, "ridged", 4, spec["seed"] + 2)
    grit += 0.035 * field(points, 0.45, "fractal", 3, spec["seed"] + 3)
    return points + out * grit[:, None], faces


def stone(points, faces, seed):
    """Its color: dark in the hollows, worn pale on the edges, and patches."""
    out = normals(points, faces)

    def raised(rounds):
        high = ((points - relax(points, faces, rounds)) * out).sum(1)
        return (high / high.std()).clip(-2, 2)

    edge = 0.5 * raised(4) + 0.7 * raised(40)
    patch = field(points, 9.0, "fractal", 3, seed + 5)
    speck = field(points, 0.7, "fractal", 2, seed + 6)
    grey = np.interp(patch, [-0.1, 0.6], [0, 0.6])[:, None]
    color = np.array(STONE) * (1 - grey) + np.array(GREY) * grey
    low = np.interp(edge, [-1.5, 0.1], [0.95, 0])[:, None]
    high = np.interp(edge, [0.3, 2.2], [0, 0.75])[:, None]
    color = color * (1 - low) + np.array(HOLLOW) * low
    color = color * (1 - high) + np.array(EDGE) * high
    return (color * (1 + 0.16 * speck[:, None])).clip(0.01, 0.9)


def mesh(name, points, faces):
    data = bpy.data.meshes.new(name)
    data.from_pydata(points.tolist(), [], faces.tolist())
    data.polygons.foreach_set("use_smooth", np.ones(len(faces), bool))
    obj = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(obj)
    return obj


def only(*objects):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = objects[-1]


def bake(dense, light, name, size):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.use_denoising = False
    settings = scene.render.bake
    settings.use_selected_to_active, settings.margin = True, 8
    settings.cage_extrusion, settings.max_ray_distance = 1.6, 3.6
    only(light)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(66), island_margin=0.01)
    bpy.ops.object.mode_set(mode="OBJECT")

    paint = bpy.data.materials.new("paint")
    paint.use_nodes = True
    nodes, links = paint.node_tree.nodes, paint.node_tree.links
    colors = nodes.new("ShaderNodeAttribute")
    colors.attribute_name = "stone"
    glow = nodes.new("ShaderNodeEmission")
    links.new(colors.outputs["Color"], glow.inputs[0])
    links.new(glow.outputs[0], nodes["Material Output"].inputs[0])
    dense.data.materials.append(paint)

    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    light.data.materials.append(mat)
    made = {}
    scene.world = scene.world or bpy.data.worlds.new("w")
    scene.world.light_settings.distance = 6.0
    for part, kind, samples in (("base", "EMIT", 4), ("normal", "NORMAL", 4), ("ao", "AO", 48)):
        image = bpy.data.images.new(f"{name}_{part}", size, size)
        image.colorspace_settings.name = "sRGB" if part == "base" else "Non-Color"
        node = nodes.new("ShaderNodeTexImage")
        node.image = image
        nodes.active = node
        scene.cycles.samples = samples
        only(dense, light)
        bpy.ops.object.bake(type=kind)
        made[part] = node
    # glTF keeps occlusion, roughness and metal in one picture.
    image = made["ao"].image
    pixels = np.empty(size * size * 4, np.float32)
    image.pixels.foreach_get(pixels)
    pixels = pixels.reshape(-1, 4)
    pixels[:, 1], pixels[:, 2] = 0.92, 0.0
    image.pixels.foreach_set(pixels.ravel())
    for node in made.values():
        node.image.pack()

    bsdf = nodes["Principled BSDF"]
    links.new(made["base"].outputs[0], bsdf.inputs["Base Color"])
    parts = nodes.new("ShaderNodeSeparateColor")
    links.new(made["ao"].outputs[0], parts.inputs[0])
    links.new(parts.outputs[1], bsdf.inputs["Roughness"])
    links.new(parts.outputs[2], bsdf.inputs["Metallic"])
    bend = nodes.new("ShaderNodeNormalMap")
    links.new(made["normal"].outputs[0], bend.inputs["Color"])
    links.new(bend.outputs[0], bsdf.inputs["Normal"])
    # glTF reads occlusion from a group of this name.
    group = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    group.interface.new_socket("Occlusion", socket_type="NodeSocketFloat")
    node = nodes.new("ShaderNodeGroup")
    node.node_tree = group
    links.new(parts.outputs[0], node.inputs["Occlusion"])


def build(name):
    spec = ROCKS[name]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    shape = np.load(os.path.join(HERE, name + ".npz"))
    points, faces = shape["points"].astype(float), shape["faces"]
    fine, fine_faces = sculpt(points, faces, spec)
    dense = mesh("dense", fine, fine_faces)
    colors = np.ones((len(fine), 4), np.float32)
    colors[:, :3] = stone(fine, fine_faces, spec["seed"])
    layer = dense.data.attributes.new("stone", "FLOAT_COLOR", "POINT")
    layer.data.foreach_set("color", colors.ravel())
    # The light mesh is the dense one's first points: splitting only adds.
    for _ in range(spec["coarser"]):
        faces = np.stack([faces[k::4, 0] for k in range(3)], 1)
    light = mesh(name, fine[: faces.max() + 1], faces)
    bake(dense, light, name, spec["size"])
    bpy.data.objects.remove(dense)
    only(light)
    out = os.path.normpath(os.path.join(OUT, name + ".glb"))
    bpy.ops.export_scene.gltf(
        filepath=out,
        export_format="GLB",
        use_selection=True,
        export_yup=True,
        export_tangents=False,
        export_image_format="JPEG",
        export_image_quality=88,
        export_animations=False,
    )
    print(f"{name}: {len(faces)} triangles, {os.path.getsize(out) // 1024} KB")


for rock in ARGS or ROCKS:
    build(rock)
