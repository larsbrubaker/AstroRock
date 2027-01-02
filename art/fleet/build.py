"""Build the editable enemy fleet. Units are sprite pixels, nose +Y, Z up.
blender -b --factory-startup --python-exit-code 1 -P art/fleet/build.py
For an edited blend, open it in Blender and run this script with -- --export.
"""
import sys
from pathlib import Path
from math import sin, cos, pi, tau
import bpy
from mathutils import Vector

HERE = Path(__file__).resolve().parent
OUT = HERE.parent.parent / 'assets/models'
SIDES = (-1, 1)


def paint(label, rgb, metal=.45, rough=.32, glow=0):
    mat = bpy.data.materials.new(label)
    mat.use_nodes = True
    shader = mat.node_tree.nodes['Principled BSDF'].inputs
    mat.diffuse_color = shader['Base Color'].default_value = (*rgb, 1)
    shader['Metallic'].default_value = metal
    shader['Roughness'].default_value = rough
    shader['Emission Color'].default_value = (*rgb, 1)
    shader['Emission Strength'].default_value = glow
    return mat


def finish(label, mat, smooth=True):
    obj = bpy.context.object
    obj.name = label
    obj.data.materials.append(mat)
    obj.data.polygons.foreach_set("use_smooth", [smooth]*len(obj.data.polygons))
    return obj


def oval(name, mat, pos, dims, tilt=0):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=8 if name=='Vesicle' else 24, ring_count=5 if name=='Vesicle' else 16, location=pos)
    obj = finish(name, mat)
    obj.scale = dims
    obj.rotation_euler.x = tilt
    return obj


def rod(name, mat, a, b, r, end=None, sides=20):
    a, b = Vector(a), Vector(b)
    bpy.ops.mesh.primitive_cone_add(vertices=sides, radius1=r,
        radius2=r if end is None else end, depth=(b-a).length, location=(a+b)/2)
    obj = finish(name, mat)
    obj.rotation_euler = (b-a).to_track_quat('Z', 'Y').to_euler()
    for f in obj.data.polygons:
        f.use_smooth = len(f.vertices) == 4
    return obj


def animated(obj, index):
    obj["motion"] = index
    return obj


def export(name):
    # Apply each part's own bevel or subdivision before joining for export.
    bpy.ops.object.select_all(action='SELECT')
    bpy.context.view_layer.objects.active = bpy.context.selected_objects[0]
    bpy.ops.object.convert(target='MESH')
    if name not in ('hk','bomber','fastdeth'):
        for obj in bpy.context.scene.objects:
            if obj.type != 'MESH': continue
            mesh = obj.data
            uv = mesh.uv_layers.active or mesh.uv_layers.new()
            uv.data.foreach_set('uv',[float(obj.get('motion',0)),1.] * len(mesh.loops))
    bpy.ops.object.select_all(action='SELECT')
    bpy.context.view_layer.objects.active = bpy.context.selected_objects[0]
    bpy.ops.object.join()
    bpy.ops.export_scene.gltf(filepath=str(OUT/(name+'.glb')), export_format='GLB',
        export_yup=True, export_animations=False, export_apply=True)


bpy.context.preferences.filepaths.save_version = 0
exec((HERE/'objects.py').read_text())
exec((HERE/'enemies.py').read_text())
exec((HERE/'speaker.py').read_text())
if '--export' in sys.argv:
    export(Path(bpy.data.filepath).stem)
else:
    for name, build in [('hk',hunter),('bomber',bomber),('fastdeth',fast),
                        ('bombg',razor), ('spkball',spike),
                        ('rapid',lambda: cage(False)), ('spred',lambda: cage(True)),
                        ('gun01',lambda: gun(False)), ('gun02',lambda: gun(True)),
                        ('health',guitar), ('pows',power), ('speak',speaker)]:
        if '--only' in sys.argv and name not in sys.argv[sys.argv.index('--only')+1:]:
            continue
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.context.preferences.filepaths.save_version = 0
        steel = paint('Titanium',(.48,.47,.47),.48)
        rim = paint('Polished',(.72,.73,.76),.65,.23)
        dark = paint('Graphite',(.075,.074,.091),.5)
        glass = paint('Indigo',(.009,.017,.064),.38,.15)
        ember = paint('Ion',(.96,.008,.003),0,.42,.83)
        gold = paint('Gold',(.98,.54,.07),.5,.26)
        blue = paint('Cyan',(.004,.45,.98),.2,.32,.37)
        yellow = paint('Yellow',(1,.73,.014),.15,.32,.64)
        build()
        bpy.ops.wm.save_as_mainfile(filepath=str(HERE/(name+'.blend')), compress=True)
        export(name)
