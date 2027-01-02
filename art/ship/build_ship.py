"""Builds the HD ship, assets/models/ship.glb, from art/ship/fit.json.

    Blender -b --factory-startup -P art/ship/build_ship.py [-- --size 1024 --save-source]

--save-source writes the separate editable parts to ship.blend. To bake
manual edits, open that file with Blender and run this script with -- --from-scene.

The sizes come from fit.json, which fit_ship.py fits to the 32 pictures of
1997; what the pictures are too small to show (the intake's grille, the
canopy's frame, the guns, panel lines) follows the game's box art.

Units are pixels of the 640x480 screen and the origin is the sprite's
hotspot, so the game puts the model where it puts the sprite. In Blender X is
right, Y is the nose, Z is up; the glb is glTF's Y up, nose along -Z.

Every surface is a procedural material, baked into one set of pictures: base
color, normal, and occlusion + roughness + metal.
"""

import json
import math
import os
import sys

import bpy
import numpy as np
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "..", "assets", "models", "ship.glb")
ARGS = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
SIZE = int(ARGS[ARGS.index("--size") + 1]) if "--size" in ARGS else 1024
F = json.load(open(os.path.join(HERE, "fit.json")))
STATIONS = [-10, -4, 2, 8, 13, 17, F["lip"]]


# --- Paint (linear light) -------------------------------------------------

YELLOW = (1.0, 0.64, 0.0)
ORANGE = (0.80, 0.20, 0.0)
RED = (0.62, 0.0, 0.0)
DARK_RED = (0.20, 0.0, 0.0)
TIP = (0.020, 0.018, 0.020)
STEEL = (0.52, 0.53, 0.78)
GUNMETAL = (0.30, 0.31, 0.42)
GLASS = (0.60, 0.66, 1.0)
GLASS_LOW = (0.045, 0.055, 0.15)
CHROME = (1.0, 1.0, 1.0)
BLACK = (0.012, 0.011, 0.014)


# --- Meshes ---------------------------------------------------------------


def along(values, y):
    """A smooth curve through the hull's stations."""
    ys, vs = np.asarray(STATIONS, float), np.asarray(values, float)
    m = np.gradient(vs, ys)
    i = np.clip(np.searchsorted(ys, y) - 1, 0, len(ys) - 2)
    h = ys[i + 1] - ys[i]
    t = (y - ys[i]) / h
    return (
        (2 * t**3 - 3 * t**2 + 1) * vs[i]
        + (t**3 - 2 * t**2 + t) * h * m[i]
        + (3 * t**2 - 2 * t**3) * vs[i + 1]
        + (t**3 - t**2) * h * m[i + 1]
    )


def mesh(name, points, faces, material, sharp=35):
    data = bpy.data.meshes.new(name)
    data.from_pydata([tuple(map(float, p)) for p in points], [], faces)
    data.validate()
    obj = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(obj)
    data.materials.append(material)
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.remove_doubles(threshold=1e-4)
    bpy.ops.mesh.normals_make_consistent(inside=False)
    bpy.ops.object.mode_set(mode="OBJECT")
    bpy.ops.object.shade_smooth_by_angle(angle=math.radians(sharp))
    obj.select_set(False)
    return obj


def rings(name, loops, material, closed_ends=(True, True), sharp=35):
    """A skin over `loops`, each a closed ring of the same number of points."""
    n, points, faces = len(loops[0]), [p for ring in loops for p in ring], []
    for a in range(len(loops) - 1):
        for k in range(n):
            j = (k + 1) % n
            faces.append((a * n + k, a * n + j, (a + 1) * n + j, (a + 1) * n + k))
    if closed_ends[0]:
        faces.append(tuple(range(n)))
    if closed_ends[1]:
        faces.append(tuple((len(loops) - 1) * n + k for k in range(n)))
    return mesh(name, points, faces, material, sharp)


def oval(x, y, z, rx, rz, n=48, power=2.0):
    """A ring across the ship: an ellipse, or squarer for a power above 2."""
    out = []
    for k in range(n):
        t = 2 * math.pi * k / n
        c, s = math.cos(t), math.sin(t)
        out.append(
            (
                x + rx * math.copysign(abs(c) ** (2 / power), c),
                y,
                z + rz * math.copysign(abs(s) ** (2 / power), s),
            )
        )
    return out


def turned(name, x, z, profile, material, n=32, tall=1.0, power=2.0, sharp=35):
    """A body turned on a line along the ship: `profile` is (y, radius)."""
    loops = [oval(x, y, z, r, r * tall, n, power) for y, r in profile]
    return rings(name, loops, material, sharp=sharp)


def hull(mat):
    """The long body, open at the front into the intake."""
    lip = F["lip"]
    ys = np.concatenate([np.linspace(-10, 17, 30), np.linspace(17, lip - 0.45, 10)[1:]])
    rx, rz, zc = (
        along([F[f"{c}{k}"] for k in range(7)], ys) for c in ("hx", "hz", "hc")
    )
    loops = [oval(0, y, c, a, b, 48, 2.15) for y, a, b, c in zip(ys, rx, rz, zc)]
    a, b, c = rx[-1] * 1.22, rz[-1] * 0.91, zc[-1]
    # Blend the wide, shallow oval into both shoulders of the nose.
    for i in range(-9, 0):
        t = (i + 10) / 9
        loops[i] = oval(0, ys[i], zc[i], rx[i] + t * (a - rx[-1]), rz[i] + t * (b - rz[-1]))

    def raked(points, y0=17.5):
        """Leans the mouth back, as the box art has it, so that it opens
        toward a camera above."""
        out = []
        for x, y, z in points:
            w = min(1.0, max(0.0, (y - y0) / (lip - 0.45 - y0)))
            out.append((x, y - 0.69 * w * w * (3 - 2 * w) * (z - c + 0.5 * b) / b, z))
        return out

    loops = [raked(ring) for ring in loops]
    # Round over the lip and back down into the intake.
    for dy, inset in ((0.18, 0.03), (0.32, 0.09), (0.40, 0.17), (0.38, 0.25)):
        loops.append(raked(oval(0, lip - 0.45 + dy, c, a - inset, b - inset, 48, 2.15)))
    body = rings("hull", loops, mat["hull"], (True, False))
    # A chrome trim inside the lip, then the dark throat.
    trim = [(0.38, 0.25), (0.47, 0.29), (0.47, 0.36), (0.33, 0.42), (-0.1, 0.44)]
    loops = [raked(oval(0, lip - 0.45 + dy, c, a - inset, b - inset, 48, 2.15)) for dy, inset in trim]
    rings("trim", loops, mat["chrome"], (False, False), 60)
    a, b = a - 0.44, b - 0.44
    throat = [(0.5, 1.0, 1.0), (1.3, 0.98, 0.98), (2.6, 0.9, 0.86)]
    loops = [raked(oval(0, lip - d, c, a * w, b * h, 48, 2.15)) for d, w, h in throat]
    rings("throat", loops, mat["intake"], (False, True))

    # A single row of polished vertical ribs across a recessed black oval.
    # Follow the rake of the opening at both ends of every rib.
    for k in range(-5, 6):
        x = k * a / 5.8
        height = b * math.sqrt(1 - (x / a) ** 2)
        loops = []
        for t in (-1.07, -0.8, 0.0, 0.8, 1.07):
            center = lip - 0.42 + 0.17 * (1 - t * t)
            loops.append(raked([
                (x + 0.093 * math.cos(q), center + 0.16 * math.sin(q), c + t * height)
                for q in (2 * math.pi * n / 12 for n in range(12))
            ]))
        rings("grille", loops, mat["chrome"], sharp=60)
    return body


def box(name, center, half, material, bevel=0.04, tilt=0.0):
    bpy.ops.mesh.primitive_cube_add(size=2, location=center, rotation=(tilt, 0, 0))
    obj = bpy.context.active_object
    obj.name, obj.scale = name, half
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    obj.data.materials.append(material)
    mod = obj.modifiers.new("edge", "BEVEL")
    mod.width, mod.segments = bevel, 2
    bpy.ops.object.modifier_apply(modifier="edge")
    bpy.ops.object.shade_smooth_by_angle(angle=math.radians(40))
    obj.select_set(False)
    return obj


def ellipsoid(name, center, radii, material, tail=1.0, n=28):
    """`tail` above 1 draws the back end out into a teardrop."""
    loops = []
    for k in range(1, n // 2):
        t = math.pi * k / (n // 2)
        r, y = math.sin(t), math.cos(t)
        if y < 0:
            r = r ** (1 + 0.35 * (tail - 1))
            y *= tail
        loops.append(oval(center[0], center[1] + y * radii[1], center[2], radii[0] * r, radii[2] * r, n))
    return rings(name, loops, material, sharp=60)


def guns(mat):
    for side in (-1, 1):
        ellipsoid(
            "pod",
            # Their outer edge is the fit's; inward they stop at the mouth.
            (side * (F["podx"] + F["podrx"] - 1.75), F["pody"] - 0.5, F["podz"]),
            (1.75, F["podry"] - 0.2, F["podrz"] * 1.2),
            mat["pod"],
            1.25,
        )
        x, z, tip = side * (F["gunx"] - 0.06), F["gunz"], F["gun1"]
        profile = [
            (15.2, 0.50), (17.6, 0.62), (17.75, 0.70), (18.35, 0.70), (18.5, 0.50),
            (18.6, 0.34), (20.3, 0.30), (20.35, 0.46), (20.6, 0.46), (20.65, 0.30),
            (20.9, 0.30), (20.95, 0.43), (tip - 0.08, 0.43), (tip, 0.36), (tip - 0.02, 0.2), (tip - 0.5, 0.18),
        ]
        turned("gun", x, z, profile, mat["gun"], 14)


def canopy(mat):
    c, r = (0, F["cany"], F["canz"]), (F["canrx"] * 0.94, F["canry"], F["canrz"] * 1.09)
    ellipsoid("canopy", c, r, mat["canopy"], 1.08, 64)
    # The frame it sits in.
    ring = []
    for k in range(64):
        t = 2 * math.pi * k / 64
        ring.append((math.cos(t), math.sin(t)))
    loops = []
    sill = 0.15
    for out, up in ((1.00, -0.25), (1.10, 0.05), (1.08, 0.2), (1.0, 0.24), (0.95, 0.15)):
        loops.append([(x * r[0] * out, c[1] + y * r[1] * out, c[2] + sill + up) for x, y in ring])
    rings("sill", loops, mat["frame"], (False, False), 50)


def vent(mat):
    """The dark slot across the top of the nose, in front of the canopy."""
    y = 10.6
    rz, zc = along([F[f"hz{k}"] for k in range(7)], y), along([F[f"hc{k}"] for k in range(7)], y)
    top = zc + rz
    box("vent", (0, y, top + 0.02), (1.15, 0.42, 0.22), mat["dark"], 0.1)
    for k in range(5):
        box("slat", ((k - 2) * 0.42, y, top + 0.2), (0.05, 0.34, 0.09), mat["gun"], 0.02)


def engines(mat):
    back, front = F["eng0"], F["eng1"]
    # Each cowl houses a vertical pair. Keep the outer envelope from
    # the silhouette fit, with round bells inside it.
    r = F["engr"] * 0.81
    for side in (-1, 1):
        x, z = side * F["engx"], F["engz"] - 0.5
        y = lambda d: back + d
        profile = [
            (front - 0.4, r * 0.97), (y(5.6), r * 0.97), (y(5.5), r * 0.9), (y(5.2), r * 0.9),
            (y(5.1), r), (y(3.9), r), (y(3.8), r * 0.92), (y(3.5), r * 0.92), (y(3.4), r),
            (y(1.5), r * 0.96), (y(1.4), r * 0.88), (y(1.2), r * 0.88), (y(1.1), r * 0.94), (y(0.1), r * 0.86), (y(0.0), r * 0.82),
            (y(0.02), r * 0.72), (y(0.15), r * 0.69),
        ]
        for row in (-1, 1):
            center = z + row * (r + 0.055)
            # Leave the aft end open. A closing face across the lip would
            # hide both the recessed liner and the root of the flame.
            loops = [oval(x, at, center, rad, rad, 32) for at, rad in profile]
            engine = rings("engine", loops, mat["engine"], (True, False), 30)
            engine["exhaust"] = True
            inner = [(y(0.12), r * 0.70), (y(1.5), r * 0.55), (y(2.2), r * 0.3)]
            loops = [oval(x, at, center, rad, rad, 32) for at, rad in inner]
            rings("nozzle", loops, mat["nozzle"], (False, True))
            turned("injector", x, center, [(y(1.7), 0.66), (y(1.45), 0.48)], mat["dark"])
        # The red cowl it grows out of, rising from the body.
        cowl = []
        for k in range(10):
            t = k / 9
            swell = math.sin(t * math.pi / 2) ** 0.75
            inward, drop = (1 - t) * 1.1, (1 - t) * 0.6
            at = (x - side * inward, front + 4.6 - 5.2 * t, z - drop)
            cowl.append(oval(*at, max(0.15, swell) * r * 1.12, max(0.12, swell) * r * 2.08, 32, 2.5))
        rings("cowl", cowl, mat["cowl"], sharp=40)


def write_ports():
    """Export the nozzle and muzzle centers in the same coordinates as the hull."""
    guns = []
    ports = []
    for obj in bpy.context.scene.objects:
        gun = obj.name.split(".")[0] == "gun"
        if not gun and not obj.get("exhaust"):
            continue
        points = [obj.matrix_world @ v.co for v in obj.data.vertices]
        end = (max if gun else min)(v.y for v in points)
        lip = [v for v in points if abs(v.y - end) < 0.001]
        center = sum(lip, Vector()) / len(lip)
        (guns if gun else ports).append([round(value, 4) for value in center])
    if len(ports) != 4:
        raise ValueError("Expected four engines with the exhaust custom property")
    if len(guns) != 2:
        raise ValueError("Expected two gun meshes")
    for name, centers in (("exhaust", ports), ("muzzles", guns)):
        with open(os.path.join(os.path.dirname(OUT), name + ".json"), "w") as file:
            json.dump(sorted(centers), file)
            file.write("\n")


def fin(name, side, which, mat):
    f = F
    root = np.array([0.6 * side, 0.0, 3.2 + (1.0 if which == "u" else -1.0)])
    tip = np.array([side * f[which + "tx"], 0.0, f[which + "tz"]])
    start = np.array([side * 1.0, 0.0, root[2]])
    axis = tip - start
    normal = np.array([-axis[2], 0, axis[0]]) / np.linalg.norm(axis)
    loops = []
    half = 14
    spans = 1 - (1 - np.linspace(0, 1, 20)) ** 1.5
    for s in spans:
        bow = 4 * s * (1 - s)
        le = f[which + "l0"] + (f[which + "l1"] - f[which + "l0"]) * s + f[which + "lb"] * bow
        te = f[which + "t0"] + (f[which + "t1"] - f[which + "t0"]) * s + f[which + "tb"] * bow
        # The point: the leading corner is cut away in a curve near the tip.
        le = min(le, te + 0.8 + (1 - s) * f[which + "cut"])
        le = te + (le - te) * (1 - 0.35 * max(0.0, (s - 0.72) / 0.28) ** 2)
        # What the fit measured is where the picture's pixels are, which
        # cover a little more than the shape does.
        le, te = le + 0.25, te - 0.3
        thick = (0.30 if which == "u" else 0.15) + (f["fth"] * (1 - s) ** 1.25 + 0.55 * f["ftt"] * s ** 0.5) * 0.92
        if s > 0.96:
            thick *= 0.55 + 0.45 * (1 - s) / 0.04
        w = (1 - np.cos(np.linspace(0, math.pi, half))) / 2
        # A wing's section: full in front, thin behind.
        h = 1.9 * np.sqrt(np.clip(w, 0, 1)) * (1 - w) ** 0.85 + 0.05 * (1 - w)
        h *= thick
        center = start + s * axis
        up = [center + np.array([0, le - (le - te) * a, 0]) + normal * b for a, b in zip(w, h)]
        down = [center + np.array([0, le - (le - te) * a, 0]) - normal * b for a, b in zip(w, h)]
        loops.append(up + down[::-1][1:-1])
    return rings(name, loops, mat["fin"], sharp=50)


def tail(mat):
    """The red back of the body between the engines, with its dark well."""
    z = F["engz"]
    profile = [(-9.0, 2.6), (-11.0, 2.3), (-12.2, 1.55), (-12.3, 1.35)]
    turned("tail", 0, z, profile, mat["tail"], 32, 1.35)
    turned("well", 0, z, [(-12.25, 1.34), (-12.35, 1.2), (-12.36, 0.3)], mat["dark"], 32, 1.35)


# --- Materials --------------------------------------------------------------


class Paint:
    """A Principled material and the sockets the bake reads from it."""

    def __init__(self, name, color, rough, metal=0.0):
        self.mat = bpy.data.materials.new(name)
        self.mat.use_nodes = True
        self.nodes, self.links = self.mat.node_tree.nodes, self.mat.node_tree.links
        self.bsdf = self.nodes["Principled BSDF"]
        self.out = self.nodes["Material Output"]
        geometry = self.nodes.new("ShaderNodeNewGeometry")
        xyz = self.nodes.new("ShaderNodeSeparateXYZ")
        self.links.new(geometry.outputs["Position"], xyz.inputs[0])
        self.x, self.y, self.z = xyz.outputs
        self.position = geometry.outputs["Position"]
        self.color, self.height = self.rgb(color), None
        self.rough, self.metal = self.value(rough), self.value(metal)

    def rgb(self, color):
        node = self.nodes.new("ShaderNodeRGB")
        node.outputs[0].default_value = (*color, 1)
        return node.outputs[0]

    def value(self, v):
        node = self.nodes.new("ShaderNodeValue")
        node.outputs[0].default_value = v
        return node.outputs[0]

    def math(self, op, a, b=0.0, c=None):
        node = self.nodes.new("ShaderNodeMath")
        node.operation = op
        for socket, v in zip(node.inputs, (a, b, c)):
            if isinstance(v, (int, float)):
                socket.default_value = v
            elif v is not None:
                self.links.new(v, socket)
        return node.outputs[0]

    def ramp(self, v, low, high):
        """0 below `low`, 1 above `high`, smoothly between."""
        node = self.nodes.new("ShaderNodeMapRange")
        node.interpolation_type = "SMOOTHSTEP"
        self.links.new(v, node.inputs[0])
        flip = low > high
        node.inputs[1].default_value, node.inputs[2].default_value = min(low, high), max(low, high)
        node.inputs[3].default_value, node.inputs[4].default_value = (1, 0) if flip else (0, 1)
        return node.outputs[0]

    def line(self, v, at, width, soft=0.04):
        """1 on the line v = at."""
        return self.ramp(self.math("ABSOLUTE", self.math("SUBTRACT", v, at)), width / 2 + soft, width / 2)

    def both(self, a, b):
        return self.math("MULTIPLY", a, b)

    def either(self, *masks):
        out = masks[0]
        for m in masks[1:]:
            out = self.math("MAXIMUM", out, m)
        return out

    def mix(self, mask, color):
        node = self.nodes.new("ShaderNodeMix")
        node.data_type = "RGBA"
        self.links.new(mask, node.inputs[0])
        self.links.new(self.color, node.inputs[6])
        self.links.new(self.rgb(color), node.inputs[7])
        self.color = node.outputs[2]

    def set_rough(self, mask, v):
        self.rough = self.math("ADD", self.math("MULTIPLY", self.rough, self.math("SUBTRACT", 1.0, mask)), self.math("MULTIPLY", mask, v))

    def set_metal(self, mask, v):
        self.metal = self.math("ADD", self.math("MULTIPLY", self.metal, self.math("SUBTRACT", 1.0, mask)), self.math("MULTIPLY", mask, v))

    def groove(self, mask, depth=1.0):
        h = self.math("MULTIPLY", mask, -depth)
        self.height = h if self.height is None else self.math("MINIMUM", self.height, h)

    def noise(self, scale, detail=3.0):
        node = self.nodes.new("ShaderNodeTexNoise")
        self.links.new(self.position, node.inputs["Vector"])
        node.inputs["Scale"].default_value, node.inputs["Detail"].default_value = scale, detail
        return node.outputs[0]

    def worn(self, scale=0.9, by=0.10):
        """Paint is never one even color: a broad, faint unevenness."""
        n = self.math("MULTIPLY_ADD", self.noise(scale), by * 2, 1 - by)
        node = self.nodes.new("ShaderNodeVectorMath")
        node.operation = "SCALE"
        self.links.new(self.color, node.inputs[0])
        self.links.new(n, node.inputs["Scale"])
        self.color = node.outputs[0]
        self.rough = self.math("ADD", self.rough, self.math("MULTIPLY_ADD", self.noise(scale * 3), 0.16, -0.08))

    def finish(self):
        self.links.new(self.color, self.bsdf.inputs["Base Color"])
        self.links.new(self.rough, self.bsdf.inputs["Roughness"])
        self.links.new(self.metal, self.bsdf.inputs["Metallic"])
        if self.height is not None:
            bump = self.nodes.new("ShaderNodeBump")
            bump.inputs["Distance"].default_value = 0.12
            self.links.new(self.height, bump.inputs["Height"])
            self.links.new(bump.outputs[0], self.bsdf.inputs["Normal"])
        return self.mat


def paints():
    out = {}
    p = Paint("hull", YELLOW, 0.34)
    # The sprite's hull: yellow nose, orange about the canopy, red behind.
    p.mix(p.ramp(p.y, 12.5, 6.0), ORANGE)
    p.mix(p.ramp(p.y, 1.6, -2.6), RED)
    # Yellow tongues taper aft on either side of the cockpit. Bake into
    # hull paint only so the glass, guns and seams stay clean.
    wave = p.both(0.42, p.math("SINE", p.both(0.63, p.y)))
    z = p.math("SUBTRACT", p.z, wave)

    def tongue(center, start, width):
        span = p.math("MULTIPLY_ADD", p.ramp(p.y, start, 13), width, 0.10)
        distance = p.math("ABSOLUTE", p.math("SUBTRACT", z, center))
        edge = p.math("SUBTRACT", distance, span)
        return p.both(p.ramp(edge, 0.15, -0.15), p.ramp(p.y, start, start + 1.5))

    flames = p.either(tongue(3.5, 0.3, 1.35), tongue(5.2, 3.0, 0.6))
    p.mix(p.both(p.ramp(p.y, 13, 6), p.ramp(p.y, -2, 3)), (0.76, 0.045, 0.0))
    p.mix(p.both(flames, 0.88), YELLOW)
    p.worn()
    ax = p.math("ABSOLUTE", p.x)
    top = p.ramp(p.z, 2.8, 3.2)
    seams = p.either(
        p.line(p.y, 12.6, 0.13),
        p.line(p.y, 18.9, 0.13),
        p.line(p.y, -2.2, 0.13),
        p.both(p.both(p.line(p.x, 0, 0.13), top), p.both(p.ramp(p.y, 11.0, 11.1), p.ramp(p.y, 20.6, 20.5))),
        p.both(p.line(p.z, 2.3, 0.13), p.both(p.ramp(p.y, 0.0, 0.1), p.ramp(p.y, 12.6, 12.5))),
    )
    p.groove(seams)
    p.mix(p.math("MULTIPLY", seams, 0.8), BLACK)
    p.set_rough(seams, 0.7)
    out["hull"] = p.finish()

    p = Paint("pod", YELLOW, 0.34)
    p.worn()
    ring = p.line(p.y, F["pody"] + 2.1, 0.12)
    p.groove(ring)
    p.mix(p.math("MULTIPLY", ring, 0.8), BLACK)
    out["pod"] = p.finish()

    p = Paint("fin", RED, 0.36)
    ax = p.math("ABSOLUTE", p.x)
    p.worn(0.7, 0.14)
    # Toward the trailing edge and the tip the red deepens.
    swept = p.math("ADD", p.y, p.math("MULTIPLY", ax, 0.55))
    p.mix(p.math("MULTIPLY", p.ramp(swept, -3.0, -11.5), 0.45), DARK_RED)
    far = p.math("SUBTRACT", ax, p.math("MULTIPLY", p.math("ADD", p.y, 17.0), 0.34))
    tips = p.ramp(far, 8.55, 8.8)
    seams = p.either(
        p.line(far, 8.5, 0.13),
        p.both(p.line(far, 4.6, 0.13), p.ramp(ax, 2.0, 2.1)),
        p.both(p.line(swept, -7.2, 0.13), p.both(p.ramp(far, 4.6, 4.7), p.ramp(far, 8.5, 8.4))),
    )
    # A pale flash inside each tip, from the box art.
    flash = p.both(p.line(far, 7.75, 0.42, 0.03), p.both(p.ramp(swept, -8.6, -8.5), p.ramp(swept, -5.7, -5.8)))
    p.mix(flash, (0.75, 0.55, 0.42))
    p.groove(seams)
    p.mix(p.math("MULTIPLY", seams, 0.75), BLACK)
    p.mix(tips, TIP)
    out["fin"] = p.finish()

    p = Paint("tail", DARK_RED, 0.45)
    p.worn()
    out["tail"] = p.finish()

    p = Paint("cowl", RED, 0.36)
    p.worn()
    edge = p.line(p.y, F["eng1"] + 0.1, 0.16)
    p.groove(edge)
    p.mix(p.math("MULTIPLY", edge, 0.8), BLACK)
    out["cowl"] = p.finish()

    # Glass: you look down through the top of it into a dark cockpit, with
    # a seat and a helmet in it, and its sides mirror the sky.
    p = Paint("canopy", GLASS, 0.20, 0.45)
    across = p.math("DIVIDE", p.x, F["canrx"] * 0.94)
    length = p.math("DIVIDE", p.math("SUBTRACT", p.y, F["cany"]), F["canry"])
    out_from_top = p.math("SQRT", p.math("ADD", p.both(across, across), p.both(length, length)))
    p.mix(p.ramp(out_from_top, 0.92, 0.30), GLASS_LOW)

    def spot(y, rx, ry):
        dx, dy = p.math("DIVIDE", p.x, rx), p.math("DIVIDE", p.math("SUBTRACT", p.y, y), ry)
        return p.ramp(p.math("SQRT", p.math("ADD", p.both(dx, dx), p.both(dy, dy))), 1.08, 0.92)

    p.mix(spot(F["cany"] - 0.75, 0.85, 0.75), (0.16, 0.05, 0.04))
    p.mix(spot(F["cany"] - 0.35, 0.44, 0.50), (0.26, 0.26, 0.30))
    p.mix(spot(F["cany"] + 1.15, 0.75, 0.22), (0.10, 0.11, 0.14))
    frame = p.either(p.line(p.y, F["cany"] - 1.3, 0.22, 0.03), p.line(p.y, F["cany"] + 2.0, 0.22, 0.03))
    p.mix(frame, GUNMETAL)
    p.set_rough(frame, 0.35)
    p.groove(p.math("SUBTRACT", 1.0, frame), 0.6)
    out["canopy"] = p.finish()

    for name, color, rough, metal in (
        ("frame", GUNMETAL, 0.38, 0.6),
        ("gun", STEEL, 0.34, 0.6),
        ("chrome", CHROME, 0.22, 0.85),
        ("intake", BLACK, 0.8, 0.0),
        ("dark", BLACK, 0.6, 0.0),
        ("nozzle", (0.16, 0.16, 0.24), 0.5, 0.2),
    ):
        p = Paint(name, color, rough, metal)
        out[name] = p.finish()

    p = Paint("engine", STEEL, 0.36, 0.15)
    p.worn(1.2, 0.16)
    burnt = p.ramp(p.y, F["eng0"] + 1.5, F["eng0"])
    p.mix(p.math("MULTIPLY", burnt, 0.3), (0.10, 0.08, 0.13))
    seam = p.line(p.z, F["engz"], 0.13)
    p.groove(seam)
    p.mix(p.math("MULTIPLY", seam, 0.7), BLACK)
    out["engine"] = p.finish()
    return out


# --- Bake and write ---------------------------------------------------------


def bake(obj):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 8
    scene.cycles.use_denoising = False
    scene.render.bake.margin = 6
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(62), island_margin=0.004, area_weight=0.2)
    bpy.ops.object.mode_set(mode="OBJECT")

    images = {}

    def run(name, kind, samples=8, socket=None, srgb=False):
        image = bpy.data.images.new(name, SIZE, SIZE, float_buffer=not srgb)
        image.colorspace_settings.name = "sRGB" if srgb else "Non-Color"
        scene.cycles.samples = samples
        undo = []
        for slot in obj.material_slots:
            nodes, links = slot.material.node_tree.nodes, slot.material.node_tree.links
            target = nodes.new("ShaderNodeTexImage")
            target.image = image
            nodes.active = target
            if socket:
                bsdf, out = nodes["Principled BSDF"], nodes["Material Output"]
                glow = nodes.new("ShaderNodeEmission")
                links.new(bsdf.inputs[socket].links[0].from_socket, glow.inputs[0])
                links.new(glow.outputs[0], out.inputs[0])
                undo.append((links, bsdf, out))
        bpy.ops.object.bake(type=kind)
        for links, bsdf, out in undo:
            links.new(bsdf.outputs[0], out.inputs[0])
        pixels = np.empty(SIZE * SIZE * 4, np.float32)
        image.pixels.foreach_get(pixels)
        images[name] = pixels.reshape(SIZE, SIZE, 4)
        return image

    base = run("ship_base", "EMIT", socket="Base Color", srgb=True)
    normal = run("ship_normal", "NORMAL", 4)
    run("rough", "EMIT", socket="Roughness")
    run("metal", "EMIT", socket="Metallic")
    scene.world = bpy.data.worlds.new("w")
    scene.world.light_settings.distance = 7.0
    run("ao", "AO", 64)
    orm = bpy.data.images.new("ship_orm", SIZE, SIZE)
    orm.colorspace_settings.name = "Non-Color"
    packed = np.ones((SIZE, SIZE, 4), np.float32)
    packed[..., 0] = images["ao"][..., 0]
    packed[..., 1] = images["rough"][..., 0]
    packed[..., 2] = images["metal"][..., 0]
    orm.pixels.foreach_set(packed.ravel())
    flat = bpy.data.images.new("ship_normal8", SIZE, SIZE)
    flat.colorspace_settings.name = "Non-Color"
    flat.pixels.foreach_set(images["ship_normal"].ravel())
    for image in (base, orm, flat):
        image.pack()
    return base, flat, orm


def one_material(obj, base, normal, orm):
    mat = bpy.data.materials.new("ship")
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    bsdf = nodes["Principled BSDF"]

    def picture(image):
        node = nodes.new("ShaderNodeTexImage")
        node.image = image
        return node.outputs[0]

    links.new(picture(base), bsdf.inputs["Base Color"])
    split = nodes.new("ShaderNodeSeparateColor")
    links.new(picture(orm), split.inputs[0])
    links.new(split.outputs[1], bsdf.inputs["Roughness"])
    links.new(split.outputs[2], bsdf.inputs["Metallic"])
    bend = nodes.new("ShaderNodeNormalMap")
    links.new(picture(normal), bend.inputs["Color"])
    links.new(bend.outputs[0], bsdf.inputs["Normal"])
    # glTF reads occlusion from a group of this name.
    group = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    group.interface.new_socket("Occlusion", socket_type="NodeSocketFloat")
    node = nodes.new("ShaderNodeGroup")
    node.node_tree = group
    links.new(split.outputs[0], node.inputs["Occlusion"])
    obj.data.materials.clear()
    obj.data.materials.append(mat)
    for face in obj.data.polygons:
        face.material_index = 0


def build():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    mat = paints()
    hull(mat)
    guns(mat)
    vent(mat)
    canopy(mat)
    engines(mat)
    tail(mat)
    for side in (-1, 1):
        for which in "ul":
            fin(f"fin_{which}{side}", side, which, mat)


def main():
    if "--from-scene" not in ARGS:
        build()
        if "--save-source" in ARGS:
            bpy.ops.wm.save_as_mainfile(filepath=os.path.join(HERE, "ship.blend"), compress=True)
    write_ports()
    for obj in bpy.context.scene.objects:
        obj.select_set(obj.type == "MESH")
    bpy.context.view_layer.objects.active = bpy.data.objects["hull"]
    bpy.ops.object.join()
    ship = bpy.context.active_object
    ship.name = "ship"
    one_material(ship, *bake(ship))
    bpy.ops.export_scene.gltf(
        filepath=os.path.normpath(OUT),
        export_format="GLB",
        export_yup=True,
        export_tangents=False,
        export_image_format="JPEG",
        export_image_quality=90,
        export_animations=False,
    )
    triangles = sum(len(f.vertices) - 2 for f in ship.data.polygons)
    low = [min(v.co[k] for v in ship.data.vertices) for k in range(3)]
    high = [max(v.co[k] for v in ship.data.vertices) for k in range(3)]
    print(f"ship: {triangles} triangles, {os.path.getsize(OUT) // 1024} KB, {low} to {high}")


main()
