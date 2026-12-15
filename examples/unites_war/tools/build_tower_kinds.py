"""Model one tower for each tower kind and render them as game sprites.

Run with Blender --background examples/unites_war/fontes/floresta/bosque_de_campanha.blend
--python-exit-code 1 --python <this script> -- --output examples/unites_war/assets/torres

The forest file is never modified. The towers are built in the forest scene, at
both bases, so they share its sun, sky light and camera. Each kind is rendered
alone: the ground catches its shadow and the rest of the forest is a holdout,
so trees in front still cover it once the sprite is drawn over the background
(exported without towers by export_forest_sprites.py). The models are saved in
fontes/torres/torres.blend for editing; the cannons are drawn by the game.

Kinds, in the order of TowerKind::ALL in src/game/tower_kinds.rs:
fortaleza (the forest's own tower), bastiao, atalaia, bombarda, santuario.
"""

import argparse
import hashlib
import json
import math
import random
import sys
from pathlib import Path

import bpy
from bpy_extras.object_utils import world_to_camera_view
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_forest_scene import SCALE, Mesh, ground, linear, point  # noqa: E402

WORLD_WIDTH = 2400
WORLD_HEIGHT = 540
BLEED = 1
PIXELS_PER_UNIT = 2
TILT = math.radians(6)
SOURCES = Path(__file__).resolve().parents[1] / 'fontes/torres'
KINDS = ['fortaleza', 'bastiao', 'atalaia', 'bombarda', 'santuario']
FACTIONS = [('jogador', 70, False), ('rival', 2330, True)]
# The world rectangle of every sprite, around its tower's x.
HALF_WIDTH = 74
TOP, BOTTOM = 40, 336
RNG = random.Random(2077)


# ---------------------------------------------------------------- materials

def existing(name):
    """A material of the forest's own tower, whatever suffix Blender gave it."""
    return next(m for m in bpy.data.materials if m.name.startswith('Floresta - ' + name))


def material(name, color, roughness=.85, emission=0.0):
    mat = bpy.data.materials.new('Torres - ' + name)
    mat.diffuse_color = (*[c / 255 for c in color], 1)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get('Principled BSDF')
    rgba = (*[linear(c) for c in color], 1)
    bsdf.inputs['Base Color'].default_value = rgba
    bsdf.inputs['Roughness'].default_value = roughness
    if emission:
        bsdf.inputs['Emission Color'].default_value = rgba
        bsdf.inputs['Emission Strength'].default_value = emission
    return mat


def palette():
    stones = [existing(n) for n in ['Pedra cinza oliva', 'Pedra clara', 'Pedra sombra', 'Argamassa']]
    return {
        'stones': stones,
        'dark_stones': [material('Pedra escura', (96, 99, 86)), material('Pedra escura clara', (118, 119, 101)),
                        material('Pedra escura sombra', (74, 79, 66)), material('Argamassa escura', (52, 57, 48))],
        'wood': existing('Madeira do portao'),
        'iron': existing('Ferro velho'),
        'bark': existing('Casca marrom'),
        'emblem': existing('Emblema dourado'),
        'banner': [existing('Bandeira verde'), existing('Bandeira vermelha')],
        'planks': material('Tabuas', (122, 88, 50)),
        'roof': material('Telhado de tabuas', (112, 52, 38)),
        'roof_dark': material('Telhado sombra', (78, 38, 30)),
        'rope': material('Corda', (171, 146, 96)),
        'brass': material('Latao', (186, 146, 70), .38),
        'powder': material('Barril de polvora', (98, 64, 38)),
        'slit': material('Seteira', (31, 33, 28)),
        'moss': [material('Musgo', (82, 128, 46)), material('Musgo claro', (121, 160, 62)),
                 material('Musgo sombra', (52, 90, 36))],
        'vine': material('Cipo', (59, 94, 40)),
        'mushroom': [material('Chapeu de cogumelo', (180, 70, 52)), material('Pe de cogumelo', (222, 206, 166))],
        'crystal': material('Cristal da floresta', (46, 190, 140), .2, emission=1.1),
        'glow': material('Brilho das runas', (80, 210, 160), .4, emission=.9),
    }


# ------------------------------------------------------------------ shapes

def frustum(mesh, bottom, w0, d0, w1, d1, height, material=0):
    """A box narrowing from (w0, d0) at `bottom` to (w1, d1) `height` above."""
    def ring(w, d, z):
        return [bottom + Vector((x * w / 2, y * d / 2, z)) for x, y in [(-1, -1), (1, -1), (1, 1), (-1, 1)]]
    a, b = ring(w0, d0, 0), ring(w1, d1, height)
    mesh.polygon(list(reversed(a)), material)
    mesh.polygon(b, material)
    for i in range(4):
        j = (i + 1) % 4
        mesh.polygon([a[i], a[j], b[j], b[i]], material)


def rbox(mesh, center, size, angle, material=0):
    """A box turned `angle` radians around the vertical axis."""
    c, s = math.cos(angle), math.sin(angle)
    hx, hy, hz = (v / 2 for v in size)
    corners = []
    for z in (-hz, hz):
        for x, y in [(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)]:
            corners.append(center + Vector((x * c - y * s, x * s + y * c, z)))
    for face in [(3, 2, 1, 0), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (4, 5, 6, 7)]:
        mesh.polygon([corners[i] for i in face], material)


def ellipsoid(mesh, center, radii, material=0, segments=14, rings=8, upper_only=False):
    rx, ry, rz = radii
    first = rings // 2 if upper_only else 0
    def v(i, j):
        theta = math.pi * j / rings - math.pi / 2
        phi = math.tau * i / segments
        return center + Vector((rx * math.cos(theta) * math.cos(phi),
                                ry * math.cos(theta) * math.sin(phi), rz * math.sin(theta)))
    for j in range(first, rings):
        for i in range(segments):
            mesh.polygon([v(i, j), v(i + 1, j), v(i + 1, j + 1), v(i, j + 1)], material)
    if upper_only:
        mesh.polygon([v(i, first) for i in reversed(range(segments))], material)


def masonry_wall(mesh, p, half, z0, z1, depth, row=16, holes=(), skip=lambda center, z: False, mats=3):
    """Staggered blocks across a flat front face from z0 to z1, cut around
    holes (x0, x1, z0, z1) such as the gate and the cannon's opening."""
    rows = int((z1 - z0) // row)
    for r in range(rows):
        z = z0 + row / 2 + r * row
        count = 3 if r % 2 else 4
        step = half * 2 / count
        cuts = [-half + i * step + (step / 2 if r % 2 else 0) for i in range(count)]
        cuts = [-half] + [c for c in cuts if -half < c < half] + [half]
        for x0, x1, h0, h1 in holes:
            if h0 < z + row / 2 and z - row / 2 < h1:
                cuts += [x0, x1]
        cuts = sorted(set(cuts))
        for a, b in zip(cuts, cuts[1:]):
            center = (a + b) / 2
            inside = any(x0 <= center <= x1 and h0 < z + row / 2 and z - row / 2 < h1 for x0, x1, h0, h1 in holes)
            if b - a < 2.5 or inside or skip(center, z):
                continue
            mesh.box(p(center, z, depth), ((b - a - .8) * SCALE, .18, (row - .9) * SCALE), RNG.randrange(mats))


def arched_door(name, col, p, mats, radius, height, depth, stones):
    """A wooden door with an arch of wedge stones and iron bands."""
    door = Mesh()
    outline = [p(-radius, 0, depth), p(radius, 0, depth), p(radius, height, depth)]
    for i in range(1, 13):
        angle = i * math.pi / 12
        outline.append(p(math.cos(angle) * radius, height + math.sin(angle) * radius * 1.1, depth))
    door.polygon(outline)
    door.object(name + ' - portao de madeira', col, [mats['wood']])
    arch = Mesh()
    for i in range(9):
        a = i * math.pi / 9
        b = (i + 1) * math.pi / 9 - .025
        r0, r1 = radius + 1, radius + 6
        arch.polygon([p(math.cos(a) * r0, height + math.sin(a) * r0 * 1.1, depth - .035),
                      p(math.cos(a) * r1, height + math.sin(a) * r1 * 1.1, depth - .035),
                      p(math.cos(b) * r1, height + math.sin(b) * r1 * 1.1, depth - .035),
                      p(math.cos(b) * r0, height + math.sin(b) * r0 * 1.1, depth - .035)], i % 3)
    arch.object(name + ' - arco do portao', col, stones, bevel=.008)
    fittings = Mesh()
    for dx in [-radius * .5, 0, radius * .5]:
        fittings.branch(p(dx, 1, depth - .015), p(dx, height + radius * .8, depth - .015), .014, .014)
    for z in [height * .3, height * .85]:
        fittings.box(p(0, z, depth - .035), (radius * 2 * SCALE * .9, .035, .06))
    fittings.object(name + ' - ferragens', col, [mats['iron']])


def flag(name, col, p, mats, enemy, x, z0, z1, depth=.1):
    """A pole from z0 to z1 with the army's banner near its top."""
    pole = Mesh()
    pole.branch(p(x, z0, depth), p(x, z1, depth), .035, .024)
    pole.object(name + ' - mastro', col, [mats['bark']])
    cloth = Mesh()
    for i in range(12):
        u0, u1 = i / 12, (i + 1) / 12
        def fp(u, v):
            return p(x + 1 + 36 * u, z1 - 2 - 7 * u - 26 * v, depth - .02 + .12 * math.sin(u * 8 - v))
        cloth.polygon([fp(u0, 0), fp(u0, 1), fp(u1, 1), fp(u1, 0)])
    obj = cloth.object(name + ' - bandeira', col, [mats['banner'][1 if enemy else 0]], smooth=True)
    thick = obj.modifiers.new('Tecido', 'SOLIDIFY')
    thick.thickness = .015
    seal = Mesh()
    ellipsoid(seal, p(x + 18, z1 - 17, depth - .19), (.17, .025, .15))
    seal.object(name + ' - selo do cla', col, [mats['emblem']], smooth=True)


def embrasure(name, col, p, mats, z, half=13, depth=-1.0):
    """The dark opening the game's cannon pokes out of, with a stone lintel."""
    hole = Mesh()
    hole.box(p(0, z, depth - .02), (half * 2 * SCALE, .06, 20 * SCALE))
    hole.object(name + ' - seteira do canhao', col, [mats['slit']])
    lintel = Mesh()
    lintel.box(p(0, z + 13, depth - .07), ((half * 2 + 10) * SCALE, .2, 6 * SCALE), 1)
    lintel.box(p(0, z - 12, depth - .07), ((half * 2 + 8) * SCALE, .24, 5 * SCALE), 2)
    lintel.object(name + ' - moldura do canhao', col, mats['stones'], bevel=.01)


# ------------------------------------------------------------------- kinds

def tower_frame(x, enemy):
    base = point(x, ground(x), .3)
    sign = -1 if enemy else 1

    def p(dx, z, depth=0):
        return base + Vector((sign * dx * SCALE, depth, z * SCALE))
    return p, sign


def build_bastion(name, col, x, enemy, mats):
    """A squat keep on a sloped plinth, with buttresses and a double parapet."""
    p, sign = tower_frame(x, enemy)
    stones = mats['dark_stones']
    core = Mesh()
    frustum(core, p(0, 0, .15), 3.05, 2.7, 2.75, 2.35, 26 * SCALE, 2)
    core.box(p(0, 70, .15), (2.7, 2.3, 88 * SCALE), 3)
    core.object(name + ' - estrutura', col, stones, bevel=.03)
    blocks = Mesh()
    masonry_wall(blocks, p, 52, 26, 110, -1.03, row=14, holes=[(-20, 20, 0, 46), (-16, 16, 62, 84)])
    for side in [-1, 1]:
        for j in range(4):
            for r in range(6):
                blocks.box(p(side * 54.5, 33 + r * 14, -.85 + j * .55), (.18, .5, 13 * SCALE), RNG.randrange(3))
    blocks.object(name + ' - blocos de pedra', col, stones, bevel=.017)
    buttress = Mesh()
    for side in [-1, 1]:
        frustum(buttress, p(side * 47, 0, -1.25), 16 * SCALE, .7, 11 * SCALE, .35, 64 * SCALE, 1)
    buttress.object(name + ' - contrafortes', col, stones, bevel=.02)
    rim = Mesh()
    rim.box(p(0, 116, .15), (2.95, 2.55, 8 * SCALE), 1)
    rim.box(p(0, 121, .15), (3.05, 2.65, 3 * SCALE), 2)
    for i in range(6):
        dx = -50 + i * 20
        rim.box(p(dx, 129, -1.1), (.36, .32, 13 * SCALE), RNG.randrange(2))
        rim.box(p(dx, 129, 1.3), (.36, .32, 13 * SCALE), RNG.randrange(2))
    for y in [-.5, .1, .7]:
        for dx in [-51, 51]:
            rim.box(p(dx, 129, y), (.32, .36, 13 * SCALE), 1)
    rim.object(name + ' - ameias', col, stones, bevel=.022)
    slits = Mesh()
    for dx in [-30, 30]:
        slits.box(p(dx, 98, -1.05), (3 * SCALE, .05, 12 * SCALE))
    slits.object(name + ' - seteiras', col, [mats['slit']])
    turrets = Mesh()
    roofs = Mesh()
    for side in [-1, 1]:
        turrets.branch(p(side * 50, 96, -.75), p(side * 50, 134, -.75), .36, .36, 0, sides=16)
        turrets.branch(p(side * 50, 134, -.75), p(side * 50, 140, -.75), .42, .42, 1, sides=16)
        frustum(turrets, p(side * 50, 86, -.75), .26, .26, .54, .54, 10 * SCALE, 2)
        roofs.branch(p(side * 50, 140, -.75), p(side * 50, 172, -.75), .5, .02, 0, sides=16)
    turrets.object(name + ' - torreoes', col, stones, bevel=.01, smooth=True)
    roofs.object(name + ' - telhados dos torreoes', col, [mats['roof'], mats['roof_dark']])
    seal = Mesh()
    seal.branch(p(0, 100, -1.04), p(0, 100, -1.08), .32, .32, 1, sides=20)
    seal.branch(p(0, 100, -1.08), p(0, 100, -1.11), .25, .25, 0, sides=20)
    seal.object(name + ' - selo do cla', col, [mats['emblem'], mats['iron']], smooth=True)
    embrasure(name, col, p, mats, 72, depth=-1.03)
    arched_door(name, col, p, mats, 13, 22, -1.16, stones)
    flag(name, col, p, mats, enemy, -22, 120, 174)
    return {'cannon': 72, 'top': 182}


def build_watchtower(name, col, x, enemy, mats):
    """A slender stone shaft under a wooden lookout with a shingled roof."""
    p, sign = tower_frame(x, enemy)
    stones = mats['stones']
    core = Mesh()
    frustum(core, p(0, 0, .15), 66 * SCALE, 1.75, 54 * SCALE, 1.45, 122 * SCALE, 3)
    core.object(name + ' - estrutura', col, stones, bevel=.025)
    blocks = Mesh()
    for r in range(8):
        z = 8 + r * 14.5
        half = 32 - z * 6 / 122
        depth = -.88 + z * .15 / 122
        cuts = [-half, -half / 3, half / 3, half] if r % 2 else [-half, 0, half]
        for a, b in zip(cuts, cuts[1:]):
            c = (a + b) / 2
            if z < 40 and abs(c) < 15:
                continue
            blocks.box(p(c, z, depth), ((b - a - .8) * SCALE, .16, 13.6 * SCALE), RNG.randrange(3))
    blocks.object(name + ' - blocos de pedra', col, stones, bevel=.015)
    arched_door(name, col, p, mats, 11, 20, -.92, stones)
    slits = Mesh()
    for z in [62, 92]:
        slits.box(p(0, z, -.86), (3 * SCALE, .05, 11 * SCALE))
    slits.object(name + ' - seteiras', col, [mats['slit']])
    deck = Mesh()
    deck.box(p(0, 126, .1), (98 * SCALE, 2.3, 6 * SCALE))
    for i in range(7):
        deck.box(p(-42 + i * 14, 122, -1.17), (12 * SCALE, .06, 3 * SCALE))
    deck.object(name + ' - plataforma', col, [mats['planks']], bevel=.01)
    struts = Mesh()
    for side in [-1, 1]:
        for y in [-.9, .9]:
            struts.branch(p(side * 26, 96, y), p(side * 47, 123, y), .05, .05)
    for side in [-1, 1]:
        for y in [-1.05, 1.15]:
            struts.branch(p(side * 46, 129, y), p(side * 46, 170, y), .05, .045)
    struts.object(name + ' - vigas', col, [mats['wood']])
    rail = Mesh()
    for z in [138, 148]:
        rail.branch(p(-46, z, -1.12), p(46, z, -1.12), .025, .025)
    for i in range(1, 6):
        rail.branch(p(-46 + i * 15.3, 129, -1.12), p(-46 + i * 15.3, 149, -1.12), .022, .022)
    rail.object(name + ' - parapeito', col, [mats['planks']])
    roof = Mesh()
    eave = [p(-56, 168, -1.45), p(56, 168, -1.45), p(56, 168, 1.6), p(-56, 168, 1.6)]
    apex = p(0, 206, .1)
    for i in range(4):
        roof.polygon([eave[i], eave[(i + 1) % 4], apex], 0 if i == 0 else 1)
    roof.polygon(list(reversed(eave)), 1)
    roof.object(name + ' - telhado', col, [mats['roof'], mats['roof_dark']])
    shingles = Mesh()
    for r in range(4):
        z = 171 + r * 9
        half = 54 - r * 13
        depth = -1.4 + r * .33
        for i in range(int(half * 2 // 12)):
            shingles.box(p(-half + 6 + i * 12, z, depth - .03), (11 * SCALE, .05, 5 * SCALE), r % 2)
    shingles.object(name + ' - telhas', col, [mats['roof'], mats['roof_dark']], bevel=.006)
    flag(name, col, p, mats, enemy, 0, 202, 224)
    return {'cannon': 136, 'top': 232}


def build_bombard(name, col, x, enemy, mats):
    """A round drum tower in iron bands, with shot and powder at its foot."""
    p, sign = tower_frame(x, enemy)
    stones = mats['stones']
    radius = 1.32
    core = Mesh()
    core.branch(p(0, 0, .2), p(0, 96, .2), radius, radius - .06, 3, sides=28)
    core.object(name + ' - estrutura', col, stones, bevel=.02, smooth=True)
    center = p(0, 0, .2)
    blocks = Mesh()
    for r in range(7):
        z = 6 + r * 13
        offset = .5 if r % 2 else 0
        for k in range(-5, 6):
            angle = (k + offset) * math.radians(17)
            if abs(angle) > math.radians(92):
                continue
            if (z < 44 and abs(k + offset) < 1.6) or (64 < z < 90 and abs(k + offset) < 1.4):
                continue
            pos = center + Vector((math.sin(angle) * (radius + .05), -math.cos(angle) * (radius + .05), z * SCALE))
            rbox(blocks, pos, (.36, .14, 12 * SCALE), angle, RNG.randrange(3))
    blocks.object(name + ' - blocos de pedra', col, stones, bevel=.012)
    bands = Mesh()
    for z in [2, 46, 92]:
        bands.branch(p(0, z, .2), p(0, z + 4, .2), radius + .11, radius + .11, sides=28)
    bands.object(name + ' - cintas de ferro', col, [mats['iron']], smooth=True)
    rim = Mesh()
    rim.branch(p(0, 96, .2), p(0, 104, .2), radius + .22, radius + .22, 1, sides=28)
    for k in range(-3, 4):
        angle = k * math.radians(26)
        pos = center + Vector((math.sin(angle) * (radius + .12), -math.cos(angle) * (radius + .12), 112 * SCALE))
        rbox(rim, pos, (.36, .3, 14 * SCALE), angle, RNG.randrange(2))
    rim.object(name + ' - ameias', col, stones, bevel=.02)
    embrasure(name, col, p, mats, 78, half=15, depth=-1.15)
    arched_door(name, col, p, mats, 12, 21, -1.36, stones)
    shot = Mesh()
    for row, count in enumerate([3, 2, 1]):
        for i in range(count):
            dx = -58 + i * 11.6 + row * 5.8
            ellipsoid(shot, p(dx, 5.6 + row * 9.5, -1.35), (.145, .145, .145), segments=14, rings=9)
    shot.object(name + ' - balas empilhadas', col, [mats['iron']], smooth=True)
    barrels = Mesh()
    for dx, depth in [(48, -1.15), (58, -.45)]:
        barrels.branch(p(dx, 0, depth), p(dx, 22, depth), .3, .3, sides=16)
    barrels.object(name + ' - barris de polvora', col, [mats['powder']], smooth=True)
    hoops = Mesh()
    for dx, depth in [(48, -1.15), (58, -.45)]:
        for z in [3, 17.5]:
            hoops.branch(p(dx, z, depth), p(dx, z + 1.6, depth), .315, .315, sides=16)
    hoops.object(name + ' - aros dos barris', col, [mats['iron']], smooth=True)
    flag(name, col, p, mats, enemy, -6, 104, 158)
    return {'cannon': 78, 'top': 166}


def build_sanctuary(name, col, x, enemy, mats):
    """An old tower that moss has claimed, with a glowing crystal on top."""
    p, sign = tower_frame(x, enemy)
    stones = mats['stones']
    core = Mesh()
    core.box(p(0, 64, .15), (2.0, 1.95, 128 * SCALE), 3)
    core.object(name + ' - estrutura', col, stones, bevel=.025)
    blocks = Mesh()
    masonry_wall(blocks, p, 40, 0, 128, -.87, holes=[(-24, 24, 0, 56), (-16, 16, 76, 100)],
                 skip=lambda c, z: RNG.random() < .08)
    for side in [-1, 1]:
        for r in range(8):
            for j in range(3):
                blocks.box(p(side * 40, 8 + r * 16, -.57 + j * .57), (.18, .55, 15.1 * SCALE), RNG.randrange(3))
    blocks.object(name + ' - blocos de pedra', col, stones, bevel=.017)
    rim = Mesh()
    rim.box(p(0, 133, .1), (2.36, 2.18, 10 * SCALE), 1)
    for i in range(5):
        dx = -42 + i * 21
        if i == 3:
            continue  # A fallen merlon.
        rim.box(p(dx, 146, -.88), (.34, .35, .43), 1)
    for y in [-.36, .2, .74]:
        for dx in [-42, 42]:
            rim.box(p(dx, 146, y), (.34, .35, .43), 1)
    rim.object(name + ' - ameias', col, stones, bevel=.022)
    embrasure(name, col, p, mats, 88, depth=-.9)
    arched_door(name, col, p, mats, 16, 28, -.99, stones)
    moss = Mesh()
    rng = random.Random(31 if enemy else 13)
    for dx in [-42, -21, 0, 42]:
        ellipsoid(moss, p(dx, 151, -.86), (.22, .24, .1), rng.randrange(3), segments=10, rings=6)
    for dx in [-34, -12, 14, 34]:
        ellipsoid(moss, p(dx + rng.uniform(-3, 3), 137, -1.15), (rng.uniform(.25, .4), .1, .12), rng.randrange(3),
                  segments=12, rings=6)
    for _ in range(16):
        dx, z = rng.uniform(-38, 38), rng.uniform(6, 128)
        if (z < 52 and abs(dx) < 22) or (70 < z < 108 and abs(dx) < 20):
            continue
        ellipsoid(moss, p(dx, z, -1.06), (rng.uniform(.12, .3), .06, rng.uniform(.08, .18)),
                  rng.randrange(3), segments=10, rings=6)
    for side in [-1, 1]:
        ellipsoid(moss, p(side * 40, 4, -.3), (.5, 1.2, .16), 2, segments=12, rings=6)
    moss.object(name + ' - musgo', col, mats['moss'], smooth=True)
    vines = Mesh()
    leaves = Mesh()
    for start in [-34, 30, -8]:
        x0, z = start, 140
        while z > 14:
            x1 = x0 + rng.uniform(-6, 6)
            z1 = z - rng.uniform(9, 14)
            if not (70 < z1 < 108 and abs(x1) < 20):
                vines.branch(p(x0, z, -1.1), p(x1, z1, -1.1), .022, .02, sides=6)
                ellipsoid(leaves, p(x1 + rng.choice([-2.5, 2.5]), z1, -1.13), (.08, .02, .05), rng.randrange(2),
                          segments=8, rings=4)
            x0, z = x1, z1
    vines.object(name + ' - cipos', col, [mats['vine']])
    leaves.object(name + ' - folhas', col, mats['moss'][:2], smooth=True)
    roots = Mesh()
    for side, depth in [(-1, -.9), (1, -.6), (-1, .6)]:
        roots.branch(p(side * 36, 14, depth), p(side * 54, 0, depth - .25), .13, .05, sides=7)
    roots.object(name + ' - raizes', col, [mats['bark']])
    shrooms = Mesh()
    for dx, scale in [(-48, 1.0), (-55, .7), (47, .85)]:
        shrooms.branch(p(dx, 0, -1.2), p(dx, 7 * scale, -1.2), .04 * scale, .035 * scale, 1, sides=8)
        ellipsoid(shrooms, p(dx, 7 * scale, -1.2), (.16 * scale, .16 * scale, .1 * scale), 0, upper_only=True)
    shrooms.object(name + ' - cogumelos', col, mats['mushroom'], smooth=True)
    pedestal = Mesh()
    frustum(pedestal, p(0, 138, .1), .75, .75, .5, .5, 10 * SCALE, 1)
    pedestal.object(name + ' - pedestal', col, stones, bevel=.015)
    crystal = Mesh()
    middle, height = p(0, 166, .1), 18 * SCALE
    ring = [middle + Vector((math.cos(a) * .26, math.sin(a) * .26, 0)) for a in
            [i * math.tau / 6 + .3 for i in range(6)]]
    for i in range(6):
        j = (i + 1) % 6
        crystal.polygon([ring[i], ring[j], middle + Vector((0, 0, height))])
        crystal.polygon([ring[j], ring[i], middle - Vector((0, 0, height * .95))])
    crystal.object(name + ' - cristal', col, [mats['crystal']])
    runes = Mesh()
    for dx, z in [(-22, 114), (22, 114)]:
        runes.box(p(dx, z, -1.06), (2 * SCALE, .03, 6 * SCALE))
        runes.box(p(dx, z + 1, -1.065), (5 * SCALE, .03, 1.6 * SCALE))
    runes.object(name + ' - runas', col, [mats['glow']])
    flag(name, col, p, mats, enemy, -34, 146, 196)
    return {'cannon': 88, 'top': 204}


BUILDERS = {
    'bastiao': build_bastion,
    'atalaia': build_watchtower,
    'bombarda': build_bombard,
    'santuario': build_sanctuary,
}


# --------------------------------------------------------------- rendering

def setup_camera(scene, samples):
    """The background's camera: one pixel per half game unit, exactly."""
    width = WORLD_WIDTH + 2 * BLEED
    data = bpy.data.cameras.new('Torres - camera do jogo')
    camera = bpy.data.objects.new('Torres - camera do jogo', data)
    scene.collection.objects.link(camera)
    target = Vector((WORLD_WIDTH / 80, 0, (430 - WORLD_HEIGHT / 2) / 40))
    camera.location = target + Vector((0, -60, 60 * math.tan(TILT)))
    camera.rotation_euler = (target - camera.location).to_track_quat('-Z', 'Y').to_euler()
    data.type = 'ORTHO'
    data.ortho_scale = width / 40
    data.clip_end = 300
    scene.camera = camera
    render = scene.render
    render.resolution_x = width * PIXELS_PER_UNIT
    render.resolution_y = WORLD_HEIGHT * PIXELS_PER_UNIT
    render.resolution_percentage = 100
    render.pixel_aspect_x = 1 / math.cos(TILT)
    render.pixel_aspect_y = 1
    render.use_compositing = False
    render.use_sequencer = False
    render.film_transparent = True
    render.use_border = True
    render.use_crop_to_border = True
    render.image_settings.file_format = 'PNG'
    render.image_settings.color_mode = 'RGBA'
    render.image_settings.color_depth = '8'
    render.engine = 'CYCLES'
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.seed = 1847
    scene.cycles.device = 'CPU'
    prefs = bpy.context.preferences.addons['cycles'].preferences
    try:
        prefs.compute_device_type = 'OPTIX'
        prefs.refresh_devices()
        devices = [device for device in prefs.devices if device.type == 'OPTIX']
        if devices:
            for device in prefs.devices:
                device.use = device in devices
            scene.cycles.device = 'GPU'
    except (TypeError, RuntimeError):
        pass
    bpy.context.view_layer.update()
    for x in [0, 70, 2330, 2400]:
        y = ground(x)
        uv = world_to_camera_view(scene, camera, point(x, y, .3))
        assert abs(uv.x * width - BLEED - x) < .01 and abs((1 - uv.y) * WORLD_HEIGHT - y) < .01
    return width


def region(x):
    """The sprite's world rectangle (x, y, width, height) for a tower at x."""
    left = max(x - HALF_WIDTH, -BLEED)
    right = min(x + HALF_WIDTH, WORLD_WIDTH + BLEED)
    return left, TOP, right - left, BOTTOM - TOP


def set_border(scene, width, rect):
    x, y, w, h = rect
    px, py = (x + BLEED) * PIXELS_PER_UNIT, (WORLD_HEIGHT - y - h) * PIXELS_PER_UNIT
    # Half a pixel in, so Blender's truncation lands on the exact pixel.
    res_x, res_y = scene.render.resolution_x, scene.render.resolution_y
    scene.render.border_min_x = (px + .5) / res_x
    scene.render.border_max_x = (px + w * PIXELS_PER_UNIT + .5) / res_x
    scene.render.border_min_y = (py + .5) / res_y
    scene.render.border_max_y = (py + h * PIXELS_PER_UNIT + .5) / res_y


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--samples', type=int, default=64)
    parser.add_argument('--kinds', nargs='*', default=KINDS)
    args = parser.parse_args(sys.argv[sys.argv.index('--') + 1:])
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    source = Path(bpy.data.filepath)
    scene = bpy.data.scenes['Unites War - Floresta 3D']
    bpy.context.window.scene = scene
    mats = palette()

    forest_towers = {f: bpy.data.collections[c] for f, c in
                     [('jogador', 'FLORESTA - 08 - Torre do cla'), ('rival', 'FLORESTA - 09 - Torre rival')]}
    root = bpy.data.collections.new('TORRES - Tipos de torre')
    scene.collection.children.link(root)
    towers = {}  # (kind, faction) -> collection
    numbers = {}
    for kind in KINDS:
        for faction, x, enemy in FACTIONS:
            if kind == 'fortaleza':
                towers[kind, faction] = forest_towers[faction]
                numbers[kind] = {'cannon': 88, 'top': 170}
                continue
            col = bpy.data.collections.new(f'TORRES - {kind} - {faction}')
            root.children.link(col)
            RNG.seed(f'{kind}-{faction}')
            numbers[kind] = BUILDERS[kind](f'{kind.capitalize()} {faction}', col, x, enemy, mats)
            towers[kind, faction] = col
    tower_objects = {o for col in towers.values() for o in col.all_objects}
    for obj in tower_objects:
        if obj.name.endswith(' - canhao'):
            obj.hide_render = True  # The game draws a cannon that aims.

    # Everything else stays for light and shadow; the ground only catches
    # the tower's shadow and the rest cuts the tower where it stands in front.
    terrain = bpy.data.collections['FLORESTA - 07 - Terreno e trilha']
    for obj in scene.objects:
        if obj in tower_objects or obj.type != 'MESH':
            continue
        if obj.name in terrain.all_objects:
            obj.is_shadow_catcher = True
        else:
            obj.is_holdout = True
            # Its shadow is in the background already: do not catch it twice.
            obj.visible_shadow = False

    width = setup_camera(scene, args.samples)
    # Names, not objects: a render can leave Python's references stale.
    members = {key: [obj.name for obj in col.all_objects] for key, col in towers.items()}
    sprites = []
    for kind in args.kinds:
        for faction, x, enemy in FACTIONS:
            for key, names in members.items():
                for name in names:
                    if not name.endswith(' - canhao'):
                        bpy.data.objects[name].hide_render = key != (kind, faction)
            rect = region(x)
            set_border(scene, width, rect)
            path = output / f'{kind}_{faction}.png'
            scene.render.filepath = str(path)
            bpy.ops.render.render(write_still=True)
            image = bpy.data.images.load(str(path), check_existing=False)
            expected = [round(rect[2] * PIXELS_PER_UNIT), round(rect[3] * PIXELS_PER_UNIT)]
            assert list(image.size) == expected, (path.name, list(image.size), expected)
            bpy.data.images.remove(image)
            sprites.append({'file': path.name, 'kind': kind, 'faction': faction, 'world_rect': rect,
                            'sha256': hashlib.sha256(path.read_bytes()).hexdigest()})
            print('TOWER_RENDERED', path.name, flush=True)

    if set(args.kinds) != set(KINDS):
        return
    rects = [region(x) for _, x, _ in FACTIONS]
    rust = [
        '// Generated by tools/build_tower_kinds.py; do not edit by hand.',
        '/// World rectangle (x, y, width, height) of the player\'s and the rival\'s tower sprite.',
        'const TOWER_RECTS: [(f32, f32, f32, f32); 2] = [',
        *[f'    ({x:.1f}, {y:.1f}, {w:.1f}, {h:.1f}),' for x, y, w, h in rects],
        '];',
        '/// Height above the ground of the cannon\'s pivot and of the health bar, per kind.',
        f'const TOWER_HEIGHTS: [(f32, f32); {len(KINDS)}] = [',
        *[f'    ({numbers[k]["cannon"]:.1f}, {numbers[k]["top"]:.1f}),' for k in KINDS],
        '];',
        f'const TOWER_PNG: [[&[u8]; 2]; {len(KINDS)}] = [',
        *[f'    [include_bytes!("{k}_jogador.png"), include_bytes!("{k}_rival.png")],' for k in KINDS],
        '];',
    ]
    (output / 'sprites.rs').write_text('\n'.join(rust) + '\n')
    manifest = {
        'source': source.name,
        'source_sha256': hashlib.sha256(source.read_bytes()).hexdigest(),
        'scene': scene.name,
        'blender_version': bpy.app.version_string,
        'pixels_per_unit': PIXELS_PER_UNIT,
        'samples': args.samples,
        'kinds': KINDS,
        'heights': numbers,
        'sprites': sprites,
    }
    (output / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')

    # Keep only the new models in an editable file of their own.
    keep = {root, *root.children_recursive}
    blocks = set(keep)
    for col in keep:
        for obj in col.objects:
            blocks.add(obj)
            if obj.data:
                blocks.add(obj.data)
                blocks.update(m for m in getattr(obj.data, 'materials', []) if m)
    SOURCES.mkdir(parents=True, exist_ok=True)
    bpy.data.libraries.write(str(SOURCES / 'torres.blend'), blocks, fake_user=True, compress=True)
    print('TOWERS_EXPORTED', json.dumps({k: numbers[k] for k in KINDS}), flush=True)


if __name__ == '__main__':
    main()
