"""Build a bipedal, humanoid dragon a little taller than the chief, rigged for the goblin pose tools.

blender -b --factory-startup --python-exit-code 1 \
  --python examples/unites_war/tools/build_dragon.py -- [--preview <folder>]

Writes fontes/dragao/dragao.blend: the collection 'Dragão' with every mesh skinned to
'Dragão - Rig'. The rig uses the bone names of the goblins and heroes (Root, Pelvis,
Spine, Chest, Neck, Head, Clavicle/UpperArm/Forearm/Hand and Thigh/Shin/Foot per side),
so Pose in animate_goblin_units.py can drive it, plus Jaw, a Tail chain and folded
wings (WingArm/WingTip). It faces -Y with +X on its right, like the troops; the toes
stand on z = 0; it wears no gear. --preview renders three views (front, the game's side view, back)
into the folder. No game asset is changed.
"""

import math
import runpy
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector
from mathutils.kdtree import KDTree

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / 'fontes' / 'dragao'
H = runpy.run_path(str(HERE / 'build_forest_scene.py'), run_name='dragon_mesh_helpers')
Mesh, linear = H['Mesh'], H['linear']
V = Vector
TAU = math.tau
UP = V((0, 0, 1))
SIDES = (-1, 1)  # -1 is the dragon's left (.L), +1 its right (.R)


def side_name(s):
    return 'L' if s < 0 else 'R'


# --- Materials ------------------------------------------------------------------

def principled(name, rgb, rough=.6, metal=0.0):
    m = bpy.data.materials.new('Dragão | ' + name)
    m.use_nodes = True
    rgba = (*map(linear, rgb), 1)
    m.diffuse_color = rgba
    p = m.node_tree.nodes['Principled BSDF']
    p.inputs['Base Color'].default_value = rgba
    p.inputs['Roughness'].default_value = rough
    p.inputs['Metallic'].default_value = metal
    return m, m.node_tree, p


def ramp(tree, stops):
    node = tree.nodes.new('ShaderNodeValToRGB')
    elements = node.color_ramp.elements
    while len(elements) < len(stops):
        elements.new(0)
    for element, (position, rgb) in zip(elements, stops):
        element.position = position
        element.color = (*map(linear, rgb), 1)
    return node


def shade(rgb, k):
    return tuple(max(0, min(255, c * k)) for c in rgb)


def scales(name, rgb, size, bump=.45, rough=.5, sss=0.0):
    """Overlapping scales: light centres, dark seams, raised cells."""
    m, tree, p = principled(name, rgb, rough)
    coords = tree.nodes.new('ShaderNodeTexCoord')
    cells = tree.nodes.new('ShaderNodeTexVoronoi')
    cells.inputs['Scale'].default_value = size
    tree.links.new(coords.outputs['Object'], cells.inputs['Vector'])
    noise = tree.nodes.new('ShaderNodeTexNoise')
    noise.inputs['Scale'].default_value = 3.0
    tree.links.new(coords.outputs['Object'], noise.inputs['Vector'])
    colour = ramp(tree, [(0, shade(rgb, 1.14)), (.5, rgb), (.86, shade(rgb, .62)), (1, shade(rgb, .45))])
    tree.links.new(cells.outputs['Distance'], colour.inputs['Fac'])
    tint = tree.nodes.new('ShaderNodeMix')
    tint.data_type = 'RGBA'
    tint.blend_type = 'MULTIPLY'
    tint.inputs[0].default_value = .55
    tree.links.new(colour.outputs['Color'], tint.inputs[6])
    blotch = ramp(tree, [(.35, (178, 178, 178)), (.65, (255, 255, 255))])
    tree.links.new(noise.outputs['Fac'], blotch.inputs['Fac'])
    tree.links.new(blotch.outputs['Color'], tint.inputs[7])
    # Creases and joints fall into shadow, as on the ogre.
    occlusion = tree.nodes.new('ShaderNodeAmbientOcclusion')
    occlusion.inputs['Distance'].default_value = .18
    crease = ramp(tree, [(0, (70, 62, 62)), (.85, (255, 255, 255))])
    tree.links.new(occlusion.outputs['AO'], crease.inputs['Fac'])
    shadowed = tree.nodes.new('ShaderNodeMix')
    shadowed.data_type = 'RGBA'
    shadowed.blend_type = 'MULTIPLY'
    shadowed.inputs[0].default_value = 1
    tree.links.new(tint.outputs[2], shadowed.inputs[6])
    tree.links.new(crease.outputs['Color'], shadowed.inputs[7])
    tree.links.new(shadowed.outputs[2], p.inputs['Base Color'])
    p.inputs['Specular IOR Level'].default_value = .28
    height = tree.nodes.new('ShaderNodeBump')
    height.inputs['Strength'].default_value = bump
    height.inputs['Distance'].default_value = .02
    invert = tree.nodes.new('ShaderNodeMath')
    invert.operation = 'SUBTRACT'
    invert.inputs[0].default_value = 1
    tree.links.new(cells.outputs['Distance'], invert.inputs[1])
    tree.links.new(invert.outputs[0], height.inputs['Height'])
    tree.links.new(height.outputs['Normal'], p.inputs['Normal'])
    if sss:
        p.inputs['Subsurface Weight'].default_value = sss
        p.inputs['Subsurface Radius'].default_value = (.12, .03, .02)
        p.inputs['Subsurface Scale'].default_value = .05
    return m


def plates(name, rgb):
    """Belly plates: horizontal ridges, worn edges."""
    m, tree, p = principled(name, rgb, .55)
    coords = tree.nodes.new('ShaderNodeTexCoord')
    noise = tree.nodes.new('ShaderNodeTexNoise')
    noise.inputs['Scale'].default_value = 18
    noise.inputs['Detail'].default_value = 6
    tree.links.new(coords.outputs['Object'], noise.inputs['Vector'])
    colour = ramp(tree, [(.3, shade(rgb, .72)), (.55, rgb), (.75, shade(rgb, 1.2))])
    tree.links.new(noise.outputs['Fac'], colour.inputs['Fac'])
    tree.links.new(colour.outputs['Color'], p.inputs['Base Color'])
    height = tree.nodes.new('ShaderNodeBump')
    height.inputs['Strength'].default_value = .25
    tree.links.new(noise.outputs['Fac'], height.inputs['Height'])
    tree.links.new(height.outputs['Normal'], p.inputs['Normal'])
    return m


def membrane(name, rgb):
    """Wing skin: thin, veined, lit from behind."""
    m, tree, p = principled(name, rgb, .62)
    coords = tree.nodes.new('ShaderNodeTexCoord')
    veins = tree.nodes.new('ShaderNodeTexVoronoi')
    veins.feature = 'DISTANCE_TO_EDGE'
    veins.inputs['Scale'].default_value = 6
    tree.links.new(coords.outputs['Object'], veins.inputs['Vector'])
    colour = ramp(tree, [(0, shade(rgb, .45)), (.05, shade(rgb, .8)), (.3, rgb)])
    tree.links.new(veins.outputs['Distance'], colour.inputs['Fac'])
    tree.links.new(colour.outputs['Color'], p.inputs['Base Color'])
    p.inputs['Subsurface Weight'].default_value = .35
    p.inputs['Subsurface Radius'].default_value = (.3, .08, .04)
    p.inputs['Subsurface Scale'].default_value = .03
    return m


def horn(name, rgb, rough=.42):
    m, tree, p = principled(name, rgb, rough)
    coords = tree.nodes.new('ShaderNodeTexCoord')
    rings = tree.nodes.new('ShaderNodeTexWave')
    rings.inputs['Scale'].default_value = 9
    rings.inputs['Distortion'].default_value = 3
    tree.links.new(coords.outputs['Object'], rings.inputs['Vector'])
    colour = ramp(tree, [(.2, shade(rgb, .7)), (.8, shade(rgb, 1.25))])
    tree.links.new(rings.outputs['Fac'], colour.inputs['Fac'])
    tree.links.new(colour.outputs['Color'], p.inputs['Base Color'])
    height = tree.nodes.new('ShaderNodeBump')
    height.inputs['Strength'].default_value = .3
    tree.links.new(rings.outputs['Fac'], height.inputs['Height'])
    tree.links.new(height.outputs['Normal'], p.inputs['Normal'])
    return m


def glow(name, rgb, strength):
    m, tree, p = principled(name, rgb, .2)
    p.inputs['Emission Color'].default_value = (*map(linear, rgb), 1)
    p.inputs['Emission Strength'].default_value = strength
    return m


def palette():
    return {
        'skin': scales('Escamas carmesim', (86, 14, 16), 34, .55, .72, sss=.05),
        'dark': scales('Escamas do dorso', (40, 8, 10), 24, .55, .68),
        'belly': plates('Placas do ventre', (132, 76, 42)),
        'wing': membrane('Membrana das asas', (100, 20, 18)),
        'horn': horn('Chifre de obsidiana', (46, 38, 36)),
        'claw': horn('Garras', (34, 29, 28), .35),
        'tooth': principled('Dentes de marfim', (230, 214, 178), .4)[0],
        'eye': glow('Olhos de brasa', (255, 168, 36), 7),
        'mouth': principled('Boca escura', (40, 8, 10), .7)[0],
    }


# --- Geometry --------------------------------------------------------------------

def frames(points):
    """Parallel-transport frames along a path: (point, tangent, u, v)."""
    pts = [V(p) for p in points]
    result = []
    u = None
    for i, p in enumerate(pts):
        t = (pts[min(i + 1, len(pts) - 1)] - pts[max(0, i - 1)]).normalized()
        if u is None:
            u = V((1, 0, 0)) if abs(t.x) < .9 else V((0, 1, 0))
            u = (u - t * u.dot(t)).normalized()
        else:
            u = (u - t * u.dot(t)).normalized()
        result.append((p, t, u, t.cross(u)))
    return result


def sweep_rows(points, radii, sides=14, aspect=1.0):
    rows = []
    for (p, t, u, v), r in zip(frames(points), radii):
        rows.append([p + r * (u * aspect * math.cos(TAU * j / sides) + v * math.sin(TAU * j / sides))
                     for j in range(sides)])
    return rows


def skin(rows, start=None, end=None, mesh=None, material=0):
    mesh = mesh or Mesh()
    n = len(rows[0])
    for a, b in zip(rows, rows[1:]):
        for j in range(n):
            k = (j + 1) % n
            mesh.polygon([a[j], a[k], b[k], b[j]], material)
    if start is not None:
        for j in range(n):
            mesh.polygon([V(start), rows[0][(j + 1) % n], rows[0][j]], material)
    if end is not None:
        for j in range(n):
            mesh.polygon([V(end), rows[-1][j], rows[-1][(j + 1) % n]], material)
    return mesh


def tube_mesh(points, radii, sides=14, aspect=1.0, mesh=None, material=0, round_ends=True):
    rows = sweep_rows(points, radii, sides, aspect)
    pts = [V(p) for p in points]
    t0 = (pts[1] - pts[0]).normalized()
    t1 = (pts[-1] - pts[-2]).normalized()
    start = pts[0] - t0 * radii[0] * (.7 if round_ends else 0)
    end = pts[-1] + t1 * radii[-1] * (.7 if round_ends else 0)
    return skin(rows, start, end, mesh, material)


def oval_mesh(center, scale, rotation=None, mesh=None, material=0, segments=18, rings=10):
    mesh = mesh or Mesh()
    center = V(center)
    rot = rotation or Matrix.Identity(3)
    def p(i, j):
        a, t = i * TAU / segments, j * math.pi / rings
        return center + rot @ V((scale[0] * math.sin(t) * math.cos(a), scale[1] * math.sin(t) * math.sin(a),
                                 scale[2] * math.cos(t)))
    for j in range(rings):
        for i in range(segments):
            if j == 0:
                mesh.polygon([p(i, j), p(i + 1, j + 1), p(i, j + 1)], material)
            elif j == rings - 1:
                mesh.polygon([p(i, j), p(i + 1, j), p(i, j + 1)], material)
            else:
                mesh.polygon([p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)], material)
    return mesh


def cone_mesh(base, tip, radius, mesh=None, material=0, sides=8, bend=None):
    base, tip = V(base), V(tip)
    mid = base.lerp(tip, .5) + (V(bend) if bend else V())
    return tube_mesh([base, mid, tip], [radius, radius * .55, radius * .04], sides, mesh=mesh,
                     material=material, round_ends=False)


def superellipse(a, n=2.6):
    c, s = math.cos(a), math.sin(a)
    return (math.copysign(abs(c) ** (2 / n), c), math.copysign(abs(s) ** (2 / n), s))


# Torso cross-sections: z, centre y, half width, half depth, chest bulge.
TORSO = [
    (1.26, .06, .27, .22, 0),
    (1.42, .05, .36, .27, 0),
    (1.62, .03, .33, .25, .01),
    (1.86, .01, .37, .27, .04),
    (2.10, -.01, .45, .30, .07),
    (2.32, 0, .50, .30, .06),
    (2.48, .02, .44, .26, .02),
    (2.58, .03, .27, .20, 0),
]


def torso_at(z):
    for a, b in zip(TORSO, TORSO[1:]):
        if a[0] <= z <= b[0]:
            t = (z - a[0]) / (b[0] - a[0])
            return [u + (v - u) * t for u, v in zip(a[1:], b[1:])]
    return list((TORSO[0] if z < TORSO[0][0] else TORSO[-1])[1:])


def torso_point(z, a, grow=0.0):
    cy, rx, ry, bulge = torso_at(z)
    c, s = superellipse(a)
    front = max(0, -math.sin(a)) ** 2
    return V((c * (rx + grow), cy + s * (ry + grow) - bulge * front, z))


# Head cross-sections along -Y: y, centre z, half width, top, bottom.
HEAD = [
    (.13, 2.99, .14, .14, .14),
    (.03, 3.00, .21, .19, .17),
    (-.11, 2.98, .22, .18, .13),
    (-.26, 2.95, .18, .15, .10),
    (-.42, 2.92, .14, .115, .08),
    (-.56, 2.90, .12, .09, .065),
    (-.67, 2.885, .10, .075, .055),
    (-.74, 2.88, .06, .05, .04),
]
JAW = [
    (-.02, 2.80, .17, .05, .09),
    (-.20, 2.79, .155, .045, .075),
    (-.40, 2.80, .12, .035, .06),
    (-.58, 2.81, .085, .03, .045),
    (-.65, 2.815, .05, .02, .03),
]


def section_at(table, y):
    for a, b in zip(table, table[1:]):
        if b[0] <= y <= a[0]:
            t = (y - a[0]) / (b[0] - a[0])
            return [u + (v - u) * t for u, v in zip(a[1:], b[1:])]
    return list(table[-1][1:])


def head_rows(table, sides=24):
    rows = []
    for y, cz, rx, top, bottom in table:
        row = []
        for j in range(sides):
            a = TAU * j / sides
            c, s = superellipse(a, 2.3)
            row.append(V((rx * c, y, cz + (top if s > 0 else bottom) * s)))
        rows.append(row)
    return rows


# --- Rig -----------------------------------------------------------------------

# Everything above the legs is built at its old height and raised by LIFT, the
# extra leg length; the tail sinks back to the ground towards its tip.
LIFT = .20
TAIL = [(x, y, z - LIFT * k) for (x, y, z), k in zip(
    [(0, .22, 1.42), (0, .50, 1.25), (0, .82, .98), (.04, 1.12, .66), (.10, 1.38, .38),
     (.18, 1.60, .20), (.28, 1.78, .12), (.38, 1.92, .10)],
    [0, 0, .1, .35, .6, .8, .95, 1])]
TAIL_RADII = [.23, .20, .16, .12, .09, .065, .04, .012]


def arm_points(s):
    return V((s * .47, .0, 2.42)), V((s * .72, .07, 1.93)), V((s * .80, -.12, 1.48)), V((s * .82, -.20, 1.22))


def leg_points(s):
    # Digitigrade: knee forward, hock back, the foot bone runs to the ball.
    # Already in place: the body above the hips is lifted by LIFT.
    return (V((s * .27, .04, 1.42 + LIFT)), V((s * .31, -.30, .98)), V((s * .31, .22, .50)),
            V((s * .31, -.20, .09)))


def wing_points(s):
    root, wrist = V((s * .22, .28, 2.36)), V((s * .70, .55, 3.30))
    tips = [V((s * 1.0, .62, 1.0)), V((s * .74, .80, 1.18)), V((s * .44, .70, 1.55))]
    attach = V((s * .17, .30, 1.75))
    return root, wrist, tips, attach


def build_rig(collection):
    data = bpy.data.armatures.new('Dragão - Esqueleto')
    rig = bpy.data.objects.new('Dragão - Rig', data)
    collection.objects.link(rig)
    bpy.context.view_layer.objects.active = rig
    rig.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT')
    bones = data.edit_bones
    def add(name, head, tail, parent=None, connect=False, lift=True):
        b = bones.new(name)
        up = V((0, 0, LIFT if lift else 0))
        b.head, b.tail = V(head) + up, V(tail) + up
        if parent:
            b.parent = bones[parent]
            b.use_connect = connect
        return b
    add('Root', (0, 0, 0), (0, 0, .3), lift=False)
    add('Pelvis', (0, .03, 1.42), (0, .02, 1.70), 'Root')
    add('Spine', (0, .02, 1.70), (0, .0, 2.05), 'Pelvis', True)
    add('Chest', (0, .0, 2.05), (0, -.02, 2.48), 'Spine', True)
    add('Neck', (0, .0, 2.48), (0, -.05, 2.84), 'Chest')
    add('Head', (0, -.05, 2.84), (0, -.55, 2.98), 'Neck')
    add('Jaw', (0, -.04, 2.80), (0, -.62, 2.78), 'Head')
    for i, (a, b) in enumerate(zip(TAIL, TAIL[1:])):
        add(f'Tail.{i}', a, b, 'Pelvis' if i == 0 else f'Tail.{i - 1}', i > 0)
    for s in SIDES:
        n = side_name(s)
        shoulder, elbow, wrist, fingers = arm_points(s)
        add('Clavicle.' + n, (s * .10, .0, 2.40), shoulder, 'Chest')
        add('UpperArm.' + n, shoulder, elbow, 'Clavicle.' + n, True)
        add('Forearm.' + n, elbow, wrist, 'UpperArm.' + n, True)
        add('Hand.' + n, wrist, fingers, 'Forearm.' + n, True)
        hip, knee, hock, ball = leg_points(s)
        add('Thigh.' + n, hip, knee, 'Pelvis', lift=False)
        add('Shin.' + n, knee, hock, 'Thigh.' + n, True, lift=False)
        add('Foot.' + n, hock, ball, 'Shin.' + n, True, lift=False)
        root, wrist_w, tips, _ = wing_points(s)
        add('WingArm.' + n, root, wrist_w, 'Chest')
        add('WingTip.' + n, wrist_w, sum(tips, V()) / 3, 'WingArm.' + n, True)
    bpy.ops.object.mode_set(mode='OBJECT')
    rig.show_in_front = True
    rig.hide_render = True
    return rig


def segment_distance(p, a, b):
    ab = b - a
    t = max(0, min(1, (p - a).dot(ab) / ab.length_squared))
    return (p - (a + ab * t)).length


class Body:
    """Creates meshes skinned to the rig."""

    def __init__(self, collection, rig, mats):
        self.collection, self.rig, self.mats = collection, rig, mats
        self.objects = []

    def add(self, name, mesh, mats, bones, smooth=True, subsurf=1, solidify=0.0, falloff=4, lift=True):
        if lift:
            mesh.vertices = [V(v) + V((0, 0, LIFT)) for v in mesh.vertices]
        ob = mesh.object('Dragão - ' + name, self.collection, [self.mats[m] for m in mats], smooth=smooth)
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bm.to_mesh(ob.data)
        bm.free()
        ob.parent = self.rig
        ob['bones'] = list(bones)
        self.weigh(ob, lambda co: (bones, falloff))
        ob.modifiers.new('Esqueleto', 'ARMATURE').object = self.rig
        if solidify:
            ob.modifiers.new('Espessura', 'SOLIDIFY').thickness = solidify
        if subsurf:
            mod = ob.modifiers.new('Suavizar', 'SUBSURF')
            mod.levels = mod.render_levels = subsurf
        self.objects.append(ob)
        return ob

    def weigh(self, ob, bones_at):
        """Skin each vertex to the bones `bones_at(co)` names, by distance."""
        rest = {b.name: (b.head_local, b.tail_local) for b in self.rig.data.bones}
        groups = {}
        for v in ob.data.vertices:
            bones, falloff = bones_at(v.co)
            weights = {n: 1 / (segment_distance(v.co, *rest[n]) ** falloff + 1e-7) for n in bones}
            total = sum(weights.values())
            for n, w in weights.items():
                if w / total > .01:
                    if n not in groups:
                        groups[n] = ob.vertex_groups.new(name=n)
                    groups[n].add([v.index], w / total, 'REPLACE')

    def fuse(self, name, part_names, voxel=.011, fillet=.13):
        """Melt separate skin parts into one surface, rounding every joint.

        A voxel remesh unites the parts; the crease where two parts met is then
        smoothed into a fillet, so a limb grows out of the body instead of being
        plugged into it. The skin weights blend the bones of the parts nearby.
        """
        parts = [ob for ob in self.objects if ob.name.removeprefix('Dragão - ') in part_names]
        assert len(parts) == len(part_names), [ob.name for ob in parts]
        parts_bones = [list(ob['bones']) for ob in parts]
        graph = bpy.context.evaluated_depsgraph_get()
        vertices, faces, owner = [], [], []
        trees = []
        for i, ob in enumerate(parts):
            data = bpy.data.meshes.new_from_object(ob.evaluated_get(graph))
            data.transform(ob.matrix_world)
            base = len(vertices)
            tree = KDTree(len(data.vertices))
            for v in data.vertices:
                vertices.append(v.co.copy())
                owner.append(i)
                tree.insert(v.co, v.index)
            tree.balance()
            trees.append(tree)
            faces.extend([base + k for k in poly.vertices] for poly in data.polygons)
            bpy.data.meshes.remove(data)
        everything = KDTree(len(vertices))
        for i, co in enumerate(vertices):
            everything.insert(co, i)
        everything.balance()
        data = bpy.data.meshes.new('Dragão - ' + name)
        data.from_pydata(vertices, [], faces)
        ob = bpy.data.objects.new('Dragão - ' + name, data)
        self.collection.objects.link(ob)
        ob.parent = self.rig
        for part in parts:
            self.objects.remove(part)
            bpy.data.objects.remove(part)

        def bake(modifiers):
            for kind, settings in modifiers:
                mod = ob.modifiers.new(kind.title(), kind)
                for key, value in settings.items():
                    setattr(mod, key, value)
            bpy.context.view_layer.update()
            baked = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()))
            ob.modifiers.clear()
            old, ob.data = ob.data, baked
            bpy.data.meshes.remove(old)

        bake([('REMESH', {'mode': 'VOXEL', 'voxel_size': voxel, 'adaptivity': 0})])
        # Where a surface point is close to two parts, it lies in a joint.
        seam = ob.vertex_groups.new(name='Juntas')
        for v in ob.data.vertices:
            _, nearest, d = everything.find(v.co)
            mine = owner[nearest]
            other = min(trees[i].find(v.co)[2] for i in range(len(parts)) if i != mine)
            joint = max(0, 1 - max(0, other - d) / fillet)
            if joint > 0:
                seam.add([v.index], joint, 'REPLACE')
        bake([('SMOOTH', {'factor': .9, 'iterations': 40, 'vertex_group': 'Juntas'}),
              ('SMOOTH', {'factor': .5, 'iterations': 3})])
        ob.vertex_groups.clear()
        ob.data.materials.append(self.mats['skin'])
        ob.data.polygons.foreach_set('use_smooth', [True] * len(ob.data.polygons))

        def bones_at(co):
            names = set()
            for _, index, _ in everything.find_n(co, 6):
                names.update(parts_bones[owner[index]])
            return sorted(names), 4
        self.weigh(ob, bones_at)
        ob.modifiers.new('Esqueleto', 'ARMATURE').object = self.rig
        self.objects.append(ob)
        print('DRAGON_FUSED', name, len(ob.data.vertices), 'vertices', flush=True)
        return ob


def build(body):
    # Torso, belt and belly plates.
    rows = []
    for z, *_ in TORSO:
        rows.append([torso_point(z, TAU * j / 28) for j in range(28)])
    body.add('Tronco', skin(rows, V((0, .06, 1.16)), V((0, .03, 2.62))), ['skin'], ['Pelvis', 'Spine', 'Chest'])
    mesh = Mesh()
    for k in range(10):
        z0 = 1.40 + k * .105
        z1 = z0 + .125
        # Narrow at the groin, widest across the chest; each plate's ends sink
        # into the skin so the row reads as part of the body, not a vest.
        half = 34 + 22 * math.sin(math.pi * min(1, (k + 1) / 8)) ** .7
        arc = [math.radians(270 - half + 2 * half * i / 14) for i in range(15)]
        lift = [math.sin(math.pi * i / 14) ** .6 for i in range(15)]
        lower = [torso_point(z0, a, .002 + .02 * u) for a, u in zip(arc, lift)]
        upper = [torso_point(z1, a, -.004 + .006 * u) for a, u in zip(arc, lift)]
        for i in range(len(arc) - 1):
            mesh.polygon([lower[i], lower[i + 1], upper[i + 1], upper[i]])
    body.add('Placas do ventre', mesh, ['belly'], ['Pelvis', 'Spine', 'Chest'], solidify=.01)
    # Neck, head and jaw.
    neck = [(0, .02, 2.42), (0, -.03, 2.64), (0, -.05, 2.82), (0, -.01, 2.96)]
    body.add('Pescoço', tube_mesh(neck, [.25, .21, .18, .15], 18), ['skin'], ['Chest', 'Neck', 'Head'])
    mesh = Mesh()
    for k in range(5):
        t0, t1 = .05 + k * .16, .05 + k * .16 + .2
        ring = []
        for t in (t0, t1):
            p = V(neck[0]).lerp(V(neck[2]), t)
            r = .25 + (.18 - .25) * t
            ring.append([p + V((r * f * math.cos(a), -r * (f + .02) * abs(math.sin(a)), 0))
                         for a, f in [(math.radians(30 + 15 * i), .99 + .06 * math.sin(math.pi * i / 8) ** .6)
                                      for i in range(9)]])
        for i in range(len(ring[0]) - 1):
            mesh.polygon([ring[0][i], ring[0][i + 1], ring[1][i + 1], ring[1][i]])
    body.add('Placas da garganta', mesh, ['belly'], ['Chest', 'Neck'], solidify=.01)
    rows = head_rows(HEAD)
    body.add('Cabeça', skin(rows, V((0, .19, 2.99)), V((0, -.775, 2.88))), ['skin'], ['Head'], falloff=2)
    rows = head_rows(JAW, 20)
    body.add('Mandíbula', skin(rows, V((0, .02, 2.80)), V((0, -.675, 2.815))), ['skin'], ['Jaw'])
    mesh = Mesh()
    for s in SIDES:
        # Fangs along the upper lip, the longest near the middle of the snout.
        for y, length in [(-.66, .05), (-.58, .07), (-.49, .10), (-.40, .06), (-.32, .05), (-.24, .04)]:
            cz, rx, top, bottom = section_at(HEAD, y)
            base = V((s * (rx - .025), y, cz - bottom * .75))
            cone_mesh(base, base + V((0, -.01, -length)), .022, mesh)
        for y in (-.55, -.42):
            cz, rx, top, bottom = section_at(JAW, y)
            base = V((s * (rx - .02), y, cz + top * .7))
            cone_mesh(base, base + V((0, 0, .045)), .016, mesh)
    body.add('Presas', mesh, ['tooth'], ['Head'], subsurf=0, smooth=False)
    mesh = Mesh()
    for s in SIDES:
        oval_mesh((s * .145, -.29, 3.02), (.04, .055, .028), Matrix.Rotation(s * .35, 3, 'Z'), mesh)
    body.add('Olhos', mesh, ['eye'], ['Head'], subsurf=0)
    mesh = Mesh()
    for s in SIDES:
        oval_mesh((s * .05, -.735, 2.92), (.022, .02, .014), mesh=mesh)
    oval_mesh((0, -.36, 2.835), (.105, .30, .012), mesh=mesh)
    body.add('Narinas e boca', mesh, ['mouth'], ['Head'], subsurf=0)
    mesh = Mesh()
    for s in SIDES:
        tube_mesh([(s * .09, -.44, 3.00), (s * .155, -.30, 3.07), (s * .19, -.14, 3.11), (s * .17, -.02, 3.13)],
                  [.025, .042, .045, .03], 10, mesh=mesh)
        # Snout ridge horns and two rows of cheek spikes.
        cone_mesh((s * .04, -.62, 2.95), (s * .05, -.58, 3.03), .03, mesh)
    body.add('Sobrancelhas', mesh, ['skin'], ['Head'])
    mesh = Mesh()
    for s in SIDES:
        tube_mesh([(s * .10, -.02, 3.08), (s * .15, .08, 3.20), (s * .21, .30, 3.36), (s * .25, .55, 3.43),
                   (s * .24, .78, 3.35), (s * .20, .90, 3.22)], [.085, .08, .065, .045, .022, .004], 12,
                  mesh=mesh, round_ends=False)
        tube_mesh([(s * .17, .04, 2.98), (s * .29, .22, 2.95), (s * .37, .38, 2.87)],
                  [.045, .03, .004], 10, mesh=mesh, round_ends=False)
        for y, z, out in [(-.10, 2.86, .25), (.02, 2.84, .27)]:
            cone_mesh((s * (out - .06), y, z), (s * (out + .06), y + .14, z - .03), .028, mesh)
    body.add('Chifres', mesh, ['horn'], ['Head'], subsurf=0)

    # Spines along the neck, the back and the tail.
    mesh = Mesh()
    ridge = [(V((0, .17, 2.98)), .09), (V((0, .21, 2.80)), .10), (V((0, .25, 2.62)), .11),
             (V((0, .30, 2.42)), .14), (V((0, .33, 2.20)), .15), (V((0, .31, 1.98)), .13),
             (V((0, .30, 1.76)), .11), (V((0, .30, 1.56)), .09)]
    for p, h in ridge:
        cone_mesh(p, p + V((0, .5, .87)).normalized() * h * 1.4, h * .34, mesh, bend=(0, .04, -.02))
    for (p, t, u, v), r in list(zip(frames(TAIL), TAIL_RADII))[1:-1]:
        back = (V((0, 0, 1)) - t * t.z).normalized()
        base = p + back * r * .85
        cone_mesh(base, base + (back * 1.2 + t * .8).normalized() * max(.04, r * .55), r * .3, mesh)
    body.add('Espinhos dorsais', mesh, ['dark'], ['Neck', 'Chest', 'Spine', 'Pelvis'] +
             [f'Tail.{i}' for i in range(len(TAIL) - 1)], subsurf=0)

    # Tail with a bony fork at the tip.
    tail_bones = [f'Tail.{i}' for i in range(len(TAIL) - 1)]
    body.add('Cauda', tube_mesh(TAIL, TAIL_RADII, 16, 1.1), ['skin'], ['Pelvis'] + tail_bones)
    mesh = Mesh()
    tip = V(TAIL[-1])
    for dz, dx in [(.07, .02), (-.03, .06)]:
        cone_mesh(tip - V((.06, .06, 0)), tip + V((.10 + dx, .16, dz)), .035, mesh)
    body.add('Ponta da cauda', mesh, ['horn'], tail_bones[-2:], subsurf=0)

    for s in SIDES:
        n = side_name(s)
        shoulder, elbow, wrist, fingers = arm_points(s)
        arm = [shoulder + V((s * -.04, 0, .02)), shoulder.lerp(elbow, .45), elbow, elbow.lerp(wrist, .35), wrist]
        body.add('Braço ' + n, tube_mesh(arm, [.17, .14, .115, .125, .085], 16),
                 ['skin'], ['Chest', 'Clavicle.' + n, 'UpperArm.' + n, 'Forearm.' + n, 'Hand.' + n])
        body.add('Ombro ' + n, oval_mesh(shoulder + V((s * .01, 0, -.01)), (.165, .16, .15)),
                 ['skin'], ['Clavicle.' + n, 'UpperArm.' + n])
        # The clawed hand.
        palm = wrist + V((s * .01, -.04, -.10))
        mesh = oval_mesh(palm, (.085, .10, .11))
        claws = Mesh()
        for dx in (-.045, 0, .045):
            base = palm + V((dx, -.06, -.05))
            knuckle = base + V((0, -.07, -.10))
            end = knuckle + V((0, .02, -.09))
            tube_mesh([base, knuckle, end], [.04, .035, .028], 10, mesh=mesh)
            cone_mesh(end, end + V((0, .07, -.06)), .024, claws, bend=(0, -.01, -.02))
        thumb = palm + V((-s * .07, -.05, 0))
        tube_mesh([thumb, thumb + V((-s * .03, -.07, -.06))], [.035, .027], 10, mesh=mesh)
        cone_mesh(thumb + V((-s * .03, -.07, -.06)), thumb + V((-s * .03, -.11, -.12)), .025, claws)
        body.add('Mão ' + n, mesh, ['skin'], ['Hand.' + n])
        body.add('Garras da mão ' + n, claws, ['claw'], ['Hand.' + n], subsurf=0)

        hip, knee, hock, ball = leg_points(s)
        leg = [hip + V((0, .02, .08)), hip.lerp(knee, .5) + V((0, -.03, 0)), knee, knee.lerp(hock, .45), hock, ball]
        body.add('Perna ' + n, tube_mesh(leg, [.29, .27, .165, .135, .105, .095], 16),
                 ['skin'], ['Pelvis', 'Thigh.' + n, 'Shin.' + n, 'Foot.' + n], lift=False)
        mesh = Mesh()
        claws = Mesh()
        for dx, reach in [(-.095, .34), (0, .40), (.095, .34)]:
            base = ball + V((dx * s, 0, -.005))
            toe = base + V((dx * s * .5, -reach * .8, -.03))
            tube_mesh([base, base.lerp(toe, .5) + V((0, 0, .015)), toe], [.07, .06, .045], 10, mesh=mesh)
            cone_mesh(toe, V((toe.x, toe.y - .14, .004)), .042, claws, bend=(0, 0, .02))
        dew = hock.lerp(ball, .55)
        cone_mesh(dew + V((0, .06, 0)), V((dew.x, dew.y + .20, .02)), .038, claws)
        body.add('Pé ' + n, mesh, ['skin'], ['Foot.' + n], lift=False)
        body.add('Garras do pé ' + n, claws, ['claw'], ['Foot.' + n], subsurf=0, lift=False)

        # Folded wing: arm bone up to the wrist, fingers down along the back.
        root, wrist_w, tips, attach = wing_points(s)
        bones = ['Chest', 'WingArm.' + n, 'WingTip.' + n]
        mesh = tube_mesh([root, root.lerp(wrist_w, .5) + V((s * .05, -.02, 0)), wrist_w], [.075, .065, .05], 12)
        for tip_point in tips:
            mid = wrist_w.lerp(tip_point, .45) + V((s * .04, .05, 0))
            tube_mesh([wrist_w, mid, tip_point], [.035, .026, .01], 8, mesh=mesh)
        body.add('Ossos da asa ' + n, mesh, ['dark'], bones)
        claws = cone_mesh(wrist_w, wrist_w + V((s * .05, -.06, .17)), .035, bend=(0, -.02, 0))
        body.add('Garra da asa ' + n, claws, ['claw'], bones[1:], subsurf=0)
        mesh = Mesh()
        outline = [root, attach] + tips[::-1]
        for a, b, scallop in zip(outline, outline[1:], [0, .16, .2, .2]):
            normal = (a - wrist_w).cross(b - wrist_w).normalized()
            if normal.y < 0:
                normal = -normal
            grid = []
            for i in range(7):
                t = i / 6
                row = []
                for j in range(7):
                    u = j / 6
                    edge = a.lerp(b, u)
                    edge = edge + (wrist_w - edge) * scallop * math.sin(math.pi * u)
                    row.append(wrist_w.lerp(edge, t) + normal * .05 * math.sin(math.pi * u) * math.sin(math.pi * t))
                grid.append(row)
            for i in range(6):
                for j in range(6):
                    mesh.polygon([grid[i][j], grid[i][j + 1], grid[i + 1][j + 1], grid[i + 1][j]])
        body.add('Membrana da asa ' + n, mesh, ['wing'], bones, solidify=.012, subsurf=0)

    # One continuous skin: limbs, neck and tail grow out of the body.
    body.fuse('Corpo', ['Tronco', 'Pescoço', 'Cabeça', 'Sobrancelhas', 'Cauda'] +
              [f'{part} {n}' for part in ('Braço', 'Ombro', 'Mão', 'Perna', 'Pé') for n in 'LR'])


# --- Preview -------------------------------------------------------------------------

def preview(scene, folder):
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    scene.render.engine = 'CYCLES'
    scene.cycles.samples = 48
    scene.cycles.use_denoising = True
    scene.render.film_transparent = False
    scene.render.resolution_x, scene.render.resolution_y = 640, 760
    scene.cycles.device = 'CPU'
    prefs = bpy.context.preferences.addons['cycles'].preferences
    try:
        prefs.compute_device_type = 'OPTIX'
        prefs.refresh_devices()
        devices = [d for d in prefs.devices if d.type == 'OPTIX']
        if devices:
            for d in prefs.devices:
                d.use = d in devices
            scene.cycles.device = 'GPU'
    except (TypeError, RuntimeError):
        pass
    world = bpy.data.worlds.new('Estúdio do dragão')
    world.use_nodes = True
    world.node_tree.nodes['Background'].inputs['Color'].default_value = (.20, .24, .17, 1)
    world.node_tree.nodes['Background'].inputs['Strength'].default_value = .6
    scene.world = world
    studio = bpy.data.collections.new('Estúdio de prévia')
    scene.collection.children.link(studio)
    target = V((0, .35, 1.72 + LIFT / 2))
    for loc, energy, color in [((-5, -6, 6), 900, (1, .93, .8)), ((5, -1, 4), 500, (.75, .85, 1)),
                               ((2, 6, 5), 900, (1, .8, .6))]:
        light = bpy.data.lights.new('Luz', 'AREA')
        light.energy, light.color, light.size = energy, color, 4
        ob = bpy.data.objects.new('Luz de estúdio', light)
        studio.objects.link(ob)
        ob.location = loc
        ob.rotation_euler = (target - ob.location).to_track_quat('-Z', 'Y').to_euler()
    floor = Mesh()
    floor.box((0, 0, -.05), (40, 40, .1))
    floor.object('Chão do estúdio', studio, [principled('Chão', (70, 82, 58), .9)[0]])
    camera = bpy.data.objects.new('Câmera de prévia', bpy.data.cameras.new('Prévia'))
    studio.objects.link(camera)
    camera.data.type = 'ORTHO'
    camera.data.ortho_scale = 4.7
    scene.camera = camera
    files = []
    for name, direction in [('frente', (-.55, -1, .12)), ('jogo', (-2, -1, .08)), ('costas', (.6, 1, .2))]:
        d = V(direction).normalized()
        camera.location = target + d * 12
        camera.rotation_euler = (-d).to_track_quat('-Z', 'Y').to_euler()
        path = folder / f'dragao_{name}.png'
        scene.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)
        files.append(str(path))
    print('DRAGON_PREVIEW', files, flush=True)


def main():
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.preferences.filepaths.save_version = 0
    scene = bpy.context.scene
    scene.name = 'Dragão'
    collection = bpy.data.collections.new('Dragão')
    scene.collection.children.link(collection)
    rig = build_rig(collection)
    build(Body(collection, rig, palette()))
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    points = [ob.evaluated_get(graph).matrix_world @ V(c) for ob in collection.objects if ob.type == 'MESH'
              for c in ob.evaluated_get(graph).bound_box]
    low = [min(p[i] for p in points) for i in range(3)]
    high = [max(p[i] for p in points) for i in range(3)]
    print('DRAGON_BOUNDS', [round(v, 3) for v in low], [round(v, 3) for v in high],
          'objects', len(collection.objects), flush=True)
    OUT.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT / 'dragao.blend'), compress=True)
    print('SAVED', OUT / 'dragao.blend', flush=True)
    if '--preview' in args:
        preview(scene, args[args.index('--preview') + 1])


if __name__ == '__main__':
    main()
