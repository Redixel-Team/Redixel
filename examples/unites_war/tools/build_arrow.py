"""Build the shared arrow, or export flight sprites from its edited Blender file.

blender -b --factory-startup -P tools/build_arrow.py
blender -b fontes/flecha/flecha.blend -P tools/build_arrow.py -- --export
"""
import math
import runpy
import sys
from pathlib import Path

import bpy
from mathutils import Vector

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / 'assets' / 'projeteis' / 'flecha'
SOURCE = HERE.parent / 'fontes' / 'flecha'
helpers = runpy.run_path(str(HERE / 'build_forest_scene.py'))
ASSET = 'Flecha do bosque'


def build():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.name = ASSET
    mesh = helpers['Mesh']()
    palette = [('Cedro', (126, 76, 41)), ('Ferro azulado', (92, 120, 130)),
               ('Gume claro', (198, 217, 210)), ('Pena verde', (36, 84, 73)),
               ('Pena marfim', (217, 208, 165)), ('Fio de cobre', (178, 117, 58))]
    mats = []
    for name, rgb in palette:
        mat = bpy.data.materials.new(name)
        mat.diffuse_color = (*map(helpers['linear'], rgb), 1)
        mat.use_nodes = True
        shader = mat.node_tree.nodes['Principled BSDF']
        shader.inputs['Base Color'].default_value = mat.diffuse_color
        shader.inputs['Roughness'].default_value = .5 if name.startswith(('Ferro', 'Gume')) else .78
        mats.append(mat)

    # Local +X points from nock (0) to tip (1) in both character rigs.
    mesh.branch((0, 0, 0), (.829, 0, 0), .020, .018, 0, 12)
    for x, length, radius in [(0, .036, .024), (.244, .032, .024), (.775, .047, .029)]:
        mesh.branch((x, 0, 0), (x + length, 0, 0), radius, radius, 5, 12)
    # Faceted leaf-shaped head with a raised central ridge.
    outline = [(.805, 0, 0), (.813, 0, .073), (.899, 0, .050),
               (1, 0, 0), (.899, 0, -.050), (.813, 0, -.073)]
    for side in (-1, 1):
        ridge = (.858, side * .030, 0)
        for i, a in enumerate(outline):
            b = outline[(i + 1) % len(outline)]
            mesh.polygon([a, b, ridge] if side < 0 else [b, a, ridge], 2 if i in (1, 2) else 1)
    # Barred fletching with a clipped trailing corner and a pale leading panel.
    for angle in (0, math.tau / 3, -math.tau / 3):
        def vane(x, radius):
            return (x, radius * math.sin(angle), radius * math.cos(angle))
        sections = [(.039, .058, .058), (.084, .099, .089), (.135, .147, .086),
                    (.160, .175, .079), (.246, .249, .020)]
        for i, (left, right) in enumerate(zip(sections, sections[1:])):
            a, b, h = left
            c, d, k = right
            mesh.polygon([vane(a, .014), vane(b, h), vane(d, k), vane(c, .014)], 4 if i in (0, 2) else 3)
    ob = mesh.object(ASSET, scene.collection, mats)
    ob.asset_mark()
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    camera = bpy.data.objects.new('Vista lateral', bpy.data.cameras.new('Vista lateral'))
    scene.collection.objects.link(camera)
    camera.location = (.5, -3, .35)
    camera.rotation_euler = (Vector((.5, 0, 0)) - camera.location).to_track_quat('-Z', 'Y').to_euler()
    camera.data.type = 'ORTHO'
    camera.data.ortho_scale = 1.10
    scene.camera = camera
    for loc, energy, size in [((.2, -1.4, 1.8), 65, 2), ((1, 1, .6), 40, 1)]:
        lamp = bpy.data.lights.new('Luz de estudio', 'AREA')
        lamp.energy, lamp.size = energy, size
        light = bpy.data.objects.new(lamp.name, lamp)
        scene.collection.objects.link(light)
        light.location = loc
        light.rotation_euler = (Vector((.5, 0, 0)) - light.location).to_track_quat('-Z', 'Y').to_euler()
    scene.world = bpy.data.worlds.new('Luz ambiente')
    scene.world.color = (.30, .30, .30)
    scene.render.engine = 'CYCLES'
    scene.cycles.samples = 16
    scene.render.film_transparent = True
    scene.render.resolution_x, scene.render.resolution_y = 840, 210
    scene.render.resolution_percentage = 100
    for area in bpy.context.screen.areas:
        if area.type == 'VIEW_3D':
            space = area.spaces.active
            space.shading.color_type = 'MATERIAL'
            space.overlay.show_overlays = False
            space.region_3d.view_perspective = 'CAMERA'
    SOURCE.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=str(SOURCE / 'flecha.blend'), compress=True)


def export():
    scene = bpy.context.scene
    scene.render.filepath = str(SOURCE / 'flecha.png')
    bpy.ops.render.render(write_still=True)
    scene.render.resolution_x = scene.render.resolution_y = 96
    camera = scene.camera
    orientation = camera.rotation_euler.copy()
    names = []
    for angle in range(0, 91, 5):
        camera.rotation_euler = orientation
        camera.rotation_euler.rotate_axis('Z', math.radians(angle))
        name = f'voo_{angle:02}.png'
        scene.render.filepath = str(OUT / name)
        bpy.ops.render.render(write_still=True)
        names.append(f'    include_bytes!("{name}"),')
    (OUT / 'voo.rs').write_text('// Generated by tools/build_arrow.py\n[\n' + '\n'.join(names) + '\n]\n')


if __name__ == '__main__':
    if '--export' not in sys.argv:
        build()
    export()
