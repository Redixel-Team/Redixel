"""Render the forest at night (moonlight, stars and a half moon) as game background tiles.

blender -b examples/unites_war/fontes/floresta/bosque_de_campanha.blend --python-exit-code 1 \
  --python examples/unites_war/tools/export_night_forest.py -- \
  --output examples/unites_war/assets/cenario/floresta_noite [--samples 32]

The day scene is turned into night in memory and exported by export_forest_sprites.py
with the same camera, so the ground, the river and the towers line up with the day
map. The source file is never saved. The river's outline is the day's, so the night
folder keeps no river.rs of its own.
"""

import importlib.util
import json
import math
import random
import sys
from pathlib import Path

import bpy
from mathutils import Vector

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location('export_forest_sprites', HERE / 'export_forest_sprites.py')
EXPORT = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(EXPORT)

SCENE = 'Unites War - Floresta 3D'
# Linear RGB.
SKY_HORIZON = (0.030, 0.052, 0.095)
SKY_TOP = (0.004, 0.009, 0.030)
MOONLIGHT = (0.62, 0.72, 1.0)
MOON_SCALE = 1.35


def emission(name, color, strength):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    out = nt.nodes.new('ShaderNodeOutputMaterial')
    em = nt.nodes.new('ShaderNodeEmission')
    em.inputs['Color'].default_value = (*color, 1)
    em.inputs['Strength'].default_value = strength
    nt.links.new(em.outputs['Emission'], out.inputs['Surface'])
    return m


def moon_material():
    """A waxing crescent on the 'Sol' disc: lit where the disc is not covered by an
    offset shadow circle; the shadowed part is transparent and shows the sky."""
    m = bpy.data.materials.new('Noite - Meia-lua')
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    N, L = nt.nodes.new, nt.links.new
    out = N('ShaderNodeOutputMaterial')
    tc = N('ShaderNodeTexCoord')
    sep = N('ShaderNodeSeparateXYZ')
    L(tc.outputs['Generated'], sep.inputs['Vector'])
    comb = N('ShaderNodeCombineXYZ')
    L(sep.outputs['X'], comb.inputs['X'])
    L(sep.outputs['Z'], comb.inputs['Y'])
    dist = N('ShaderNodeVectorMath')
    dist.operation = 'DISTANCE'
    L(comb.outputs['Vector'], dist.inputs[0])
    dist.inputs[1].default_value = (0.30, 0.60, 0)  # shadow circle's centre, up and to the left
    lit = N('ShaderNodeMapRange')  # 0 inside the shadow, 1 outside, with a soft terminator
    lit.inputs['From Min'].default_value, lit.inputs['From Max'].default_value = 0.43, 0.47
    L(dist.outputs['Value'], lit.inputs['Value'])
    # Faint maria: a soft noise darkens the lit face a little.
    noise = N('ShaderNodeTexNoise')
    noise.inputs['Scale'].default_value = 4.0
    noise.inputs['Detail'].default_value = 3.0
    L(tc.outputs['Generated'], noise.inputs['Vector'])
    ramp = N('ShaderNodeValToRGB')
    ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[0].color = .45, (0.78, 0.80, 0.82, 1)
    ramp.color_ramp.elements[1].position, ramp.color_ramp.elements[1].color = .62, (1.0, 0.97, 0.88, 1)
    L(noise.outputs['Fac'], ramp.inputs['Fac'])
    em = N('ShaderNodeEmission')
    em.inputs['Strength'].default_value = 0.95
    L(ramp.outputs['Color'], em.inputs['Color'])
    clear = N('ShaderNodeBsdfTransparent')
    mix = N('ShaderNodeMixShader')
    L(lit.outputs['Result'], mix.inputs['Fac'])
    L(clear.outputs['BSDF'], mix.inputs[1])
    L(em.outputs['Emission'], mix.inputs[2])
    L(mix.outputs['Shader'], out.inputs['Surface'])
    return m


def halo_material():
    """A soft radial glow that fades to fully transparent at its edge."""
    m = bpy.data.materials.new('Noite - Halo da lua')
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    N, L = nt.nodes.new, nt.links.new
    out = N('ShaderNodeOutputMaterial')
    tc = N('ShaderNodeTexCoord')
    sep = N('ShaderNodeSeparateXYZ')
    L(tc.outputs['Generated'], sep.inputs['Vector'])
    comb = N('ShaderNodeCombineXYZ')
    L(sep.outputs['X'], comb.inputs['X'])
    L(sep.outputs['Z'], comb.inputs['Y'])  # the halo is a square in XZ, facing the camera
    dist = N('ShaderNodeVectorMath')
    dist.operation = 'DISTANCE'
    L(comb.outputs['Vector'], dist.inputs[0])
    dist.inputs[1].default_value = (0.5, 0.5, 0)
    fall = N('ShaderNodeMapRange')
    fall.inputs['From Min'].default_value, fall.inputs['From Max'].default_value = 0.0, 0.5
    fall.inputs['To Min'].default_value, fall.inputs['To Max'].default_value = 1.0, 0.0
    L(dist.outputs['Value'], fall.inputs['Value'])
    square = N('ShaderNodeMath')
    square.operation = 'POWER'
    square.inputs[1].default_value = 2.4
    L(fall.outputs['Result'], square.inputs[0])
    em = N('ShaderNodeEmission')
    em.inputs['Color'].default_value = (0.45, 0.55, 0.85, 1)
    em.inputs['Strength'].default_value = 0.32
    clear = N('ShaderNodeBsdfTransparent')
    add = N('ShaderNodeAddShader')
    L(em.outputs['Emission'], add.inputs[0])
    L(clear.outputs['BSDF'], add.inputs[1])
    mix = N('ShaderNodeMixShader')
    L(square.outputs['Value'], mix.inputs['Fac'])
    L(clear.outputs['BSDF'], mix.inputs[1])
    L(add.outputs['Shader'], mix.inputs[2])
    L(mix.outputs['Shader'], out.inputs['Surface'])
    return m


def quads(name, centers, collection, material):
    """Square emitters facing the camera (-Y), one per (centre, half size)."""
    verts, faces = [], []
    for (x, y, z), h in centers:
        i = len(verts)
        verts += [(x - h, y, z - h), (x + h, y, z - h), (x + h, y, z + h), (x - h, y, z + h)]
        faces.append((i, i + 1, i + 2, i + 3))
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    obj = bpy.data.objects.new(name, mesh)
    obj.data.materials.append(material)
    obj.visible_shadow = False
    collection.objects.link(obj)
    return obj


def night(scene):
    # Ambient light from the world: a dim, cold sky.
    bg = scene.world.node_tree.nodes['Background']
    bg.inputs['Color'].default_value = (0.10, 0.14, 0.27, 1)
    bg.inputs['Strength'].default_value = 0.42
    for obj in scene.objects:
        if obj.type != 'LIGHT':
            continue
        obj.data.color = MOONLIGHT
        obj.data.energy *= 0.24 if obj.data.type == 'SUN' else 0.22

    sky = bpy.data.objects['Ceu - horizonte azul e creme']
    ramp = next(n for n in sky.active_material.node_tree.nodes if n.bl_idname == 'ShaderNodeValToRGB')
    low, high = sorted(ramp.color_ramp.elements, key=lambda e: e.position)
    low.color, high.color = (*SKY_HORIZON, 1), (*SKY_TOP, 1)

    clouds = bpy.data.materials['Floresta - Nuvens marfim.002']
    p = clouds.node_tree.nodes['Principled BSDF']
    p.inputs['Base Color'].default_value = (0.20, 0.23, 0.32, 1)
    p.inputs['Emission Color'].default_value = (0.16, 0.19, 0.30, 1)
    p.inputs['Emission Strength'].default_value = 0.12

    moon = bpy.data.objects['Sol']
    moon.name = 'Lua'
    moon.scale *= MOON_SCALE
    moon.data.materials.clear()
    moon.data.materials.append(moon_material())
    moon.visible_shadow = False
    collection = moon.users_collection[0]
    bpy.context.view_layer.update()
    center = moon.matrix_world.translation.copy()
    radius = max(moon.dimensions.x, moon.dimensions.z) / 2
    halo = 7.5 * radius
    quads('Lua - halo', [((center.x, center.y + 0.4, center.z), halo)], collection, halo_material())

    # Stars just in front of the sky plane, hidden by everything nearer.
    bbox = [sky.matrix_world @ Vector(c) for c in sky.bound_box]
    sky_y = min(v.y for v in bbox) - 0.3
    x0, x1 = min(v.x for v in bbox), max(v.x for v in bbox)
    z0, z1 = min(v.z for v in bbox), max(v.z for v in bbox)
    rng = random.Random('estrelas')
    dim, bright = [], []
    for _ in range(420):
        x = rng.uniform(x0, x1)
        z = rng.uniform(z0 + 0.25 * (z1 - z0), z1)
        if (Vector((x, z)) - Vector((center.x, center.z))).length < 2.2 * radius:
            continue
        if rng.random() < 0.18:
            bright.append(((x, sky_y, z), rng.uniform(0.030, 0.045)))
        else:
            dim.append(((x, sky_y, z), rng.uniform(0.016, 0.026)))
    quads('Estrelas - fracas', dim, collection, emission('Noite - Estrela fraca', (0.75, 0.82, 1.0), 2.2))
    quads('Estrelas - brilhantes', bright, collection, emission('Noite - Estrela brilhante', (1.0, 0.97, 0.9), 4.5))
    fires = campfires(collection)
    return {'stars': len(dim) + len(bright), 'moon': [round(v, 2) for v in center], 'sky_y': round(sky_y, 2),
            'campfires': fires}


def campfires(collection):
    """A small fire beside each camp's shelter, on the side facing the battlefield:
    a warm light on the ground and a bright ember the camera can see."""
    shelters = bpy.data.objects['Bosque - abrigos de campanha']
    points = sorted((shelters.matrix_world @ v.co for v in shelters.data.vertices), key=lambda p: p.x)
    camps, current = [], [points[0]]
    for p in points[1:]:
        if p.x - current[-1].x > 2.0:
            camps.append(current)
            current = [p]
        else:
            current.append(p)
    camps.append(current)
    flame = emission('Noite - Brasa', (1.0, 0.38, 0.08), 2.6)
    middle = sum(p.x for p in points) / len(points)
    placed = []
    for camp in camps:
        cx = sum(p.x for p in camp) / len(camp)
        ground = min(p.z for p in camp)
        x = cx + (1.25 if cx < middle else -1.25)
        y = min(p.y for p in camp) - 0.2
        light = bpy.data.lights.new('Fogueira', 'POINT')
        light.color, light.energy, light.shadow_soft_size = (1.0, 0.52, 0.2), 55.0, 0.2
        obj = bpy.data.objects.new('Fogueira', light)
        obj.location = (x, y, ground + 0.35)
        collection.objects.link(obj)
        bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=2, radius=0.07, location=(x, y, ground + 0.02))
        ember = bpy.context.active_object
        ember.scale.z = 0.45
        ember.name = 'Fogueira - brasa'
        ember.data.materials.append(flame)
        ember.visible_shadow = False
        for c in ember.users_collection:
            c.objects.unlink(ember)
        collection.objects.link(ember)
        placed.append([round(x, 2), round(y, 2), round(ground, 2)])
    return placed


def main():
    scene = bpy.data.scenes[SCENE]
    bpy.context.window.scene = scene
    info = night(scene)
    print('NIGHT_SCENE', json.dumps(info), flush=True)
    EXPORT.main()
    args = sys.argv[sys.argv.index('--') + 1:]
    output = Path(args[args.index('--output') + 1]).resolve()
    (output / 'river.rs').unlink(missing_ok=True)
    manifest = json.loads((output / 'manifest.json').read_text())
    manifest['variant'] = 'noite'
    manifest['night'] = info
    (output / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
    tiles = (output / 'tiles.rs').read_text()
    (output / 'tiles.rs').write_text(tiles.replace('tools/export_forest_sprites.py', 'tools/export_night_forest.py'))


if __name__ == '__main__':
    main()
