"""Build a weapon and a projectile for each tower kind and bake their sprites.

Run in a fresh background Blender:
blender --background --factory-startup --python-exit-code 1 \\
  --python examples/unites_war/tools/build_tower_weapons.py

The Fortaleza keeps the cannon of tools/build_cannon.py (fortaleza_NNN.png and
bala.png). The other kinds get, in assets/torres/armas:

  bastiao    morteiro de bronze, throws a tumbling stone in a high arc
  atalaia    balista, shoots an iron-tipped bolt in a straight line
  bombarda   bombarda octogonal, lobs a black bomb with a lit fuse
  santuario  cajado de raizes, casts a glowing orb from its crystal

Weapons are framed like the cannon (the pivot at the centre of a 128 game-pixel
canvas) and drawn at the same 21 aims, from 10 degrees up to 90 degrees down.
The models are saved in fontes/torres/armas.blend; armas.rs tells the game which files to load.
"""

import json
import math
import random
from pathlib import Path

import bpy
from mathutils import Vector

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'assets/torres/armas'
SOURCES = ROOT / 'fontes/torres'
UNIT = 40  # Game pixels per Blender unit, as for the cannon.
ANGLES = list(range(-10, 91, 5))
KINDS = ['fortaleza', 'bastiao', 'atalaia', 'bombarda', 'santuario']


def reset():
    bpy.ops.object.select_all(action='SELECT')
    bpy.ops.object.delete(use_global=False)
    scene = bpy.context.scene
    scene.name = 'Unites War - Armas das torres'
    return scene


def material(name, color, metallic=0.0, roughness=.6, emission=0.0, alpha=1.0):
    m = bpy.data.materials.new('Armas - ' + name)
    m.diffuse_color = (*color, 1)
    m.use_nodes = True
    bs = m.node_tree.nodes.get('Principled BSDF')
    bs.inputs['Base Color'].default_value = (*color, 1)
    bs.inputs['Metallic'].default_value = metallic
    bs.inputs['Roughness'].default_value = roughness
    if emission:
        bs.inputs['Emission Color'].default_value = (*color, 1)
        bs.inputs['Emission Strength'].default_value = emission
    if alpha < 1:
        bs.inputs['Alpha'].default_value = alpha
    return m


MATS = {}


def mats():
    if not MATS:
        MATS.update({
            'bronze': material('Bronze', (.42, .26, .08), .85, .34),
            'bronze_dark': material('Bronze escuro', (.16, .12, .06), .8, .4),
            'gold': material('Aros dourados', (.62, .46, .16), .9, .3),
            'iron': material('Ferro negro', (.055, .065, .07), .8, .36),
            'edge': material('Ferro envelhecido', (.16, .14, .095), .72, .42),
            'bore': material('Interior escuro', (.004, .005, .006), .1, .95),
            'wood': material('Madeira da balista', (.24, .13, .05), 0, .7),
            'wood_light': material('Haste clara', (.45, .3, .14), 0, .65),
            'rope': material('Corda', (.5, .4, .24), 0, .9),
            'feather': material('Penas', (.62, .55, .42), 0, .8),
            'stone': material('Pedra do morteiro', (.3, .28, .23), 0, .9),
            'bark': material('Raiz', (.17, .11, .05), 0, .85),
            'leaf': material('Folhas', (.09, .24, .05), 0, .7),
            'crystal': material('Cristal', (.02, .62, .24), 0, .15, emission=3.0),
            'orb': material('Orbe', (.08, .95, .32), 0, .2, emission=3.5),
            'halo': material('Halo do orbe', (.03, .55, .2), 0, .3, emission=1.2, alpha=.45),
            'spark': material('Faisca', (1.0, .55, .12), 0, .3, emission=12.0),
        })
    return MATS


def finish(obj, parent, mat, bevel=0.0, smooth=True):
    obj.parent = parent
    obj.data.materials.append(mat)
    if smooth:
        for p in obj.data.polygons:
            p.use_smooth = True
    if bevel:
        mod = obj.modifiers.new('Bordas gastas', 'BEVEL')
        mod.width = bevel
        mod.segments = 2
        obj.modifiers.new('Normais', 'WEIGHTED_NORMAL')
    return obj


def cylinder_x(name, parent, x0, x1, r0, r1, mat, vertices=32, bevel=.012, z=0.0):
    """A tube along +x from x0 to x1, radius r0 narrowing or widening to r1."""
    bpy.ops.mesh.primitive_cone_add(vertices=vertices, radius1=r0, radius2=r1, depth=x1 - x0,
                                    location=((x0 + x1) / 2, 0, z), rotation=(0, math.pi / 2, 0))
    obj = bpy.context.object
    obj.name = name
    return finish(obj, parent, mat, bevel)


def cylinder_y(name, parent, x, z, radius, depth, mat, vertices=24):
    bpy.ops.mesh.primitive_cylinder_add(vertices=vertices, radius=radius, depth=depth,
                                        location=(x, 0, z), rotation=(math.pi / 2, 0, 0))
    obj = bpy.context.object
    obj.name = name
    return finish(obj, parent, mat, .008)


def ring_x(name, parent, x, major, minor, mat):
    bpy.ops.mesh.primitive_torus_add(major_radius=major, minor_radius=minor, location=(x, 0, 0),
                                     rotation=(0, math.pi / 2, 0))
    obj = bpy.context.object
    obj.name = name
    return finish(obj, parent, mat)


def sphere(name, parent, location, radius, mat, scale=(1, 1, 1)):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=32, ring_count=16, radius=radius, location=location)
    obj = bpy.context.object
    obj.name = name
    obj.scale = scale
    return finish(obj, parent, mat)


def box(name, parent, location, size, mat, bevel=.01):
    bpy.ops.mesh.primitive_cube_add(size=1, location=location)
    obj = bpy.context.object
    obj.name = name
    obj.scale = size
    return finish(obj, parent, mat, bevel, smooth=False)


def tube(name, parent, points, radius, mat, resolution=12):
    """A rounded tube along a poly line, for bows, strings, roots and fuses."""
    curve = bpy.data.curves.new(name, 'CURVE')
    curve.dimensions = '3D'
    curve.bevel_depth = radius
    curve.bevel_resolution = 3
    curve.use_fill_caps = True
    spline = curve.splines.new('POLY')
    spline.points.add(len(points) - 1)
    for point, (x, y, z) in zip(spline.points, points):
        point.co = (x, y, z, 1)
    obj = bpy.data.objects.new(name, curve)
    bpy.context.scene.collection.objects.link(obj)
    obj.parent = parent
    obj.data.materials.append(mat)
    return obj


def pivot(name):
    root = bpy.data.objects.new(name, None)
    bpy.context.scene.collection.objects.link(root)
    return root


# ------------------------------------------------------------------ weapons

def build_mortar():
    m = mats()
    root = pivot('Morteiro - eixo de mira')
    cylinder_x('Morteiro - camara', root, -.34, .12, .19, .22, m['bronze'])
    cylinder_x('Morteiro - boca larga', root, .1, .6, .25, .32, m['bronze'])
    ring_x('Morteiro - borda', root, .6, .31, .045, m['gold'])
    for x in [-.3, .1, .36]:
        cylinder_x('Morteiro - cinta', root, x - .03, x + .03, .26 if x > 0 else .23, .27 if x > 0 else .23, m['gold'])
    cylinder_x('Morteiro - alma', root, .59, .6, .25, .25, m['bore'], bevel=0)
    sphere('Morteiro - pedra pronta', root, (.53, 0, 0), .2, m['stone'])
    cylinder_y('Morteiro - munhao', root, 0, 0, .09, .62, m['iron'])
    sphere('Morteiro - botao da culatra', root, (-.4, 0, 0), .1, m['bronze'])
    return root, .62


def build_ballista():
    m = mats()
    root = pivot('Balista - eixo de mira')
    box('Balista - coronha', root, (.18, 0, -.06), (1.5, .16, .13), m['wood'])
    box('Balista - trilho', root, (.38, 0, .02), (1.0, .08, .04), m['wood_light'])
    box('Balista - cabeca', root, (.72, 0, -.02), (.16, .26, .3), m['wood'])
    box('Balista - placa de ferro', root, (.81, 0, -.02), (.03, .28, .32), m['edge'])
    limb = [(.7, 0, .14), (.66, 0, .32), (.58, 0, .5), (.46, 0, .64)]
    tube('Balista - braco de cima', root, limb, .035, m['wood'])
    tube('Balista - braco de baixo', root, [(x, y, -z - .04) for x, y, z in limb], .035, m['wood'])
    tube('Balista - corda', root, [(.46, 0, .64), (.08, 0, .02), (.46, 0, -.68)], .009, m['rope'])
    cylinder_x('Balista - virote armado', root, .08, 1.12, .022, .022, m['wood_light'], vertices=12, bevel=0, z=.06)
    cylinder_x('Balista - ponta armada', root, 1.12, 1.32, .055, .004, m['iron'], vertices=12, bevel=0, z=.06)
    for k in (-1, 1):
        box('Balista - pena', root, (.17, 0, .06 + k * .045), (.16, .01, .05), m['feather'], bevel=0)
    cylinder_y('Balista - sarilho', root, -.42, -.1, .085, .36, m['wood'])
    for k in (-1, 1):
        box('Balista - manivela', root, (-.42, k * .2, -.18), (.03, .03, .2), m['edge'], bevel=0)
    cylinder_y('Balista - eixo', root, 0, -.12, .07, .3, m['iron'])
    return root, 1.32


def build_bombard():
    m = mats()
    root = pivot('Bombarda - eixo de mira')
    cylinder_x('Bombarda - tubo octogonal', root, -.32, .86, .2, .21, m['bronze_dark'], vertices=8, bevel=.02)
    cylinder_x('Bombarda - boca em sino', root, .84, 1.16, .21, .31, m['bronze_dark'], vertices=8, bevel=.015)
    for x in [-.22, .12, .5, .84]:
        cylinder_x('Bombarda - aro', root, x - .035, x + .035, .235, .235, m['gold'], vertices=8)
    ring_x('Bombarda - borda', root, 1.16, .29, .04, m['gold'])
    cylinder_x('Bombarda - alma', root, 1.15, 1.16, .23, .23, m['bore'], bevel=0)
    sphere('Bombarda - culatra', root, (-.38, 0, 0), .15, m['bronze_dark'])
    sphere('Bombarda - pomo', root, (-.53, 0, 0), .06, m['gold'])
    tube('Bombarda - pavio', root, [(-.2, 0, .2), (-.24, 0, .3), (-.18, 0, .36)], .014, m['rope'])
    cylinder_y('Bombarda - munhao', root, 0, 0, .085, .58, m['iron'])
    return root, 1.16


def build_staff():
    m = mats()
    root = pivot('Cajado de raizes - eixo de mira')
    rng = random.Random(7)
    spine = [(-.42, 0, -.04), (-.15, 0, .04), (.12, 0, -.03), (.4, 0, .04), (.7, 0, -.02), (.92, 0, .01)]
    tube('Cajado - tronco', root, spine, .11, m['bark'])
    for k in range(3):
        points = []
        for i in range(26):
            t = i / 25
            angle = t * math.tau * 2.2 + k * math.tau / 3
            points.append((-.38 + 1.28 * t, .13 * math.sin(angle), .13 * math.cos(angle)))
        tube(f'Cajado - raiz em espiral {k + 1}', root, points, .036, m['bark'])
    for k in range(3):
        angle = k * math.tau / 3 + .4
        out = Vector((0, math.sin(angle), math.cos(angle)))
        claw = [Vector((.9, 0, 0)) + out * .08, Vector((1.02, 0, 0)) + out * .21, Vector((1.2, 0, 0)) + out * .18,
                Vector((1.3, 0, 0)) + out * .08]
        tube(f'Cajado - garra {k + 1}', root, [tuple(v) for v in claw], .03, m['bark'])
    bpy.ops.mesh.primitive_cone_add(vertices=6, radius1=.15, radius2=0, depth=.32, location=(1.3, 0, 0),
                                    rotation=(0, math.pi / 2, 0))
    tip = finish(bpy.context.object, root, m['crystal'], smooth=False)
    tip.name = 'Cajado - cristal ponta'
    bpy.ops.mesh.primitive_cone_add(vertices=6, radius1=.15, radius2=0, depth=.18, location=(1.05, 0, 0),
                                    rotation=(0, -math.pi / 2, 0))
    back = finish(bpy.context.object, root, m['crystal'], smooth=False)
    back.name = 'Cajado - cristal base'
    for i in range(5):
        x = -.2 + i * .25
        sphere(f'Cajado - folha {i + 1}', root, (x, -.02, .12 * rng.choice([-1, 1])), .07, m['leaf'],
               scale=(1.6, .4, .7))
    cylinder_y('Cajado - encaixe', root, 0, 0, .1, .3, m['bark'])
    return root, 1.46


# -------------------------------------------------------------- projectiles

def build_stone():
    m = mats()
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=2, radius=.17)
    stone = bpy.context.object
    stone.name = 'Pedra do morteiro'
    rng = random.Random(11)
    for v in stone.data.vertices:
        v.co *= rng.uniform(.82, 1.12)
    stone.scale = (1.1, 1, .9)
    return finish(stone, None, m['stone'], .012, smooth=False)


def build_bolt():
    m = mats()
    root = pivot('Virote da balista')
    cylinder_x('Virote - haste', root, -.36, .3, .018, .018, m['wood_light'], vertices=12, bevel=0)
    cylinder_x('Virote - ponta', root, .3, .44, .045, .003, m['iron'], vertices=12, bevel=0)
    for k in (-1, 1):
        box('Virote - pena', root, (-.3, 0, k * .035), (.12, .008, .04), m['feather'], bevel=0)
    return root


def build_bomb():
    m = mats()
    root = pivot('Bomba com pavio')
    sphere('Bomba - ferro', root, (0, 0, 0), .15, m['iron'])
    tube('Bomba - pavio', root, [(.02, 0, .13), (.05, 0, .19), (.1, 0, .2)], .012, m['rope'])
    sphere('Bomba - faisca', root, (.11, 0, .2), .03, m['spark'])
    return root


def build_orb():
    m = mats()
    root = pivot('Orbe da floresta')
    sphere('Orbe - nucleo', root, (0, 0, 0), .085, m['orb'])
    sphere('Orbe - halo', root, (0, 0, 0), .15, m['halo'])
    return root


# ---------------------------------------------------------------- rendering

def setup(scene):
    bpy.ops.object.camera_add(location=(0, -8, 0))
    camera = bpy.context.object
    camera.rotation_euler = (Vector((0, 0, 0)) - camera.location).to_track_quat('-Z', 'Y').to_euler()
    camera.data.type = 'ORTHO'
    scene.camera = camera
    for name, location, energy, size in [('Key', (-2, -4, 5), 700, 4), ('Rim', (2, 2, 3), 900, 3)]:
        bpy.ops.object.light_add(type='AREA', location=location)
        lamp = bpy.context.object
        lamp.name = name
        lamp.data.energy = energy
        lamp.data.shape = 'DISK'
        lamp.data.size = size
        lamp.rotation_euler = (-lamp.location).to_track_quat('-Z', 'Y').to_euler()
    scene.render.engine = 'CYCLES'
    scene.cycles.samples = 32
    scene.cycles.use_denoising = True
    scene.render.film_transparent = True
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = 'PNG'
    scene.render.image_settings.color_mode = 'RGBA'
    scene.world.color = (.22, .22, .22)
    return camera


def show_only(scene, keep):
    keep = set(keep)
    for obj in scene.objects:
        if obj.type in {'MESH', 'CURVE'}:
            obj.hide_render = obj not in keep


def family(root):
    return [root, *root.children_recursive] if root.type == 'EMPTY' else [root]


def render(scene, camera, canvas, pixels, path):
    camera.data.ortho_scale = canvas
    scene.render.resolution_x = scene.render.resolution_y = pixels
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    scene = reset()
    camera = setup(scene)
    weapons = {'bastiao': build_mortar(), 'atalaia': build_ballista(), 'bombarda': build_bombard(),
               'santuario': build_staff()}
    stone, bolt, bomb, orb = build_stone(), build_bolt(), build_bomb(), build_orb()
    # Lay the models out side by side in the saved file, for editing.
    for i, (root, _) in enumerate(weapons.values()):
        root.location = (i * 3.2, 0, 0)
    for i, obj in enumerate([stone, bolt, bomb, orb]):
        obj.location = (i * 1.0, 0, -2.2)
    SOURCES.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=str(SOURCES / 'armas.blend'))

    frames = {'fortaleza': [f'fortaleza_{a + 10:03}.png' for a in ANGLES]}
    muzzle = {'fortaleza': 46.4}
    for kind, (root, reach) in weapons.items():
        root.location = (0, 0, 0)
        show_only(scene, family(root))
        frames[kind] = []
        for angle in ANGLES:
            root.rotation_euler.y = math.radians(angle)
            name = f'{kind}_{angle + 10:03}.png'
            render(scene, camera, 3.2, 192, OUT / name)
            frames[kind].append(name)
        root.rotation_euler.y = 0
        muzzle[kind] = round(reach * UNIT, 1)

    # Projectiles: frames, their canvas in game pixels and how frames are picked.
    shots = {'fortaleza': (['bala.png'], 12.5, 'still')}
    stone.location = (0, 0, 0)
    show_only(scene, [stone])
    names = []
    for i in range(8):
        stone.rotation_euler.y = i * math.tau / 8
        names.append(f'pedra_{i}.png')
        render(scene, camera, .48, 64, OUT / names[-1])
    shots['bastiao'] = (names, .48 * UNIT, 'spin')
    bolt.location = (0, 0, 0)
    show_only(scene, family(bolt))
    names = []
    for angle in ANGLES:
        bolt.rotation_euler.y = math.radians(angle)
        names.append(f'virote_{angle + 10:03}.png')
        render(scene, camera, 1.0, 96, OUT / names[-1])
    shots['atalaia'] = (names, 1.0 * UNIT, 'aim')
    bomb.location = (0, 0, 0)
    show_only(scene, family(bomb))
    render(scene, camera, .48, 64, OUT / 'bomba.png')
    shots['bombarda'] = (['bomba.png'], .48 * UNIT, 'still')
    orb.location = (0, 0, 0)
    show_only(scene, family(orb))
    render(scene, camera, .4, 64, OUT / 'orbe.png')
    shots['santuario'] = (['orbe.png'], .4 * UNIT, 'still')

    def files(names):
        return '[' + ', '.join(f'include_bytes!("{n}")' for n in names) + ']'
    rust = [
        '// Generated by tools/build_tower_weapons.py; do not edit by hand.',
        '// Kinds in the order of TowerKind::ALL; aims from -10 to 90 degrees by 5.',
        f'const WEAPON_PNG: [[&[u8]; {len(ANGLES)}]; {len(KINDS)}] = [',
        *[f'    {files(frames[k])},' for k in KINDS],
        '];',
        '/// Game pixels from the pivot to the muzzle, where shots leave.',
        f'const WEAPON_MUZZLE: [f32; {len(KINDS)}] = [{", ".join(f"{muzzle[k]:.1f}" for k in KINDS)}];',
        f'const PROJECTILE_PNG: [&[&[u8]]; {len(KINDS)}] = [',
        *[f'    &{files(shots[k][0])},' for k in KINDS],
        '];',
        '/// Side of each projectile\'s square canvas, in game pixels.',
        f'const PROJECTILE_SIZE: [f32; {len(KINDS)}] = [{", ".join(f"{shots[k][1]:.1f}" for k in KINDS)}];',
        f'const PROJECTILE_FRAMES: [ProjectileFrames; {len(KINDS)}] = [',
        *[f'    ProjectileFrames::{shots[k][2].capitalize()},' for k in KINDS],
        '];',
    ]
    (OUT / 'armas.rs').write_text('\n'.join(rust) + '\n')
    manifest = {'angle_min': -10, 'angle_step': 5, 'canvas_world_size': 128, 'pivot': [.5, .5],
                'source': 'fontes/torres/armas.blend', 'muzzle_world_distance': muzzle,
                'projectiles': {k: {'files': v[0], 'world_size': v[1], 'frames': v[2]} for k, v in shots.items()},
                'weapons': frames}
    (OUT / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
    print('WEAPONS_EXPORTED', json.dumps(muzzle), flush=True)


if __name__ == '__main__':
    main()
