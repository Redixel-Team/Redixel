"""Build the forest archer costume on the saved, animated Unites War hero.

blender -b assets/arqueiro_heroi/source.blend -P tools/style_archer_hero.py
"""

import math
import runpy
from pathlib import Path

import bpy
from mathutils import Quaternion, Vector

HERE = Path(__file__).resolve().parent
geometry = runpy.run_path(str(HERE / 'build_forest_scene.py'))
Mesh, linear = geometry['Mesh'], geometry['linear']
rig_tools = runpy.run_path(str(HERE / 'fix_archer_bow_orientation.py'))
FORWARD = Vector((-.92, -.392, 0)).normalized()
SIDE = Vector((-.392, .92, 0)).normalized()
UP = Vector((0, 0, 1))
HEAD = Vector((0, -.005, 3.01))


def clamp(value):
    return max(0, min(1, value))


def dyed(sample, name, rgb):
    mat = sample.data.materials[0].copy()
    mat.name = 'Vigia da Mata - ' + name
    color = (*map(linear, rgb), 1)
    mat.diffuse_color = color
    mat.node_tree.nodes['Principled BSDF'].inputs['Base Color'].default_value = color
    return mat


def shape_hood(p):
    local = p - HEAD
    depth, side, height = local.dot(FORWARD), local.dot(SIDE), local.z
    brow = clamp((depth - .02) / .27) * clamp(height / .35) ** 2
    tail = clamp((-depth - .09) / .27) ** 1.5
    return (p + FORWARD * (.30 * brow - .32 * tail)
            + SIDE * (.12 * side) + UP * (.08 * tail - .09 * brow))


def cape_coordinates(p):
    t = clamp((2.52 - p.z) / 2.16)
    u = clamp(.5 + (p.x - .19 * t * t) / (1 + .30 * t))
    return t, u


def shape_cape(p):
    t, u = cape_coordinates(p)
    # Three irregular cuts break the hem into large shapes at sprite scale.
    notches = sum(height * clamp(1 - abs(u - center) / width)
                  for center, width, height in [(.23, .12, .29), (.59, .16, .36), (.84, .09, .18)])
    return p + Vector(((u - .5) * (.17 + .48 * t) + .68 * t ** 1.35,
                       .13 * t + .07 * t * math.sin(5 * math.pi * u),
                       t ** 4 * (notches + .12 - .23 * u)))


def shape_mantle(p):
    flare = clamp((2.81 - p.z) / .33)
    return p + Vector((p.x * .31 * flare, p.y * .26 * flare,
                       -flare * (.045 + .13 * clamp(p.x / .45))))


def dress(scene, root):
    hood = scene.objects['Capuz - tecido com abertura profunda']
    cape = scene.objects['Capa longa - dobras e barra desgastada']
    armor = scene.objects['Bracadeira de couro L']
    pine = dyed(hood, 'capuz de pinho', (39, 82, 51))
    moss = dyed(hood, 'tecido de musgo', (60, 102, 60))
    shadow = dyed(cape, 'pano de sombra', (19, 30, 28))
    lining = dyed(cape, 'forro de samambaia', (35, 61, 45))
    hide = dyed(armor, 'couro de floresta', (43, 73, 46))
    for ob in root.children_recursive:
        if ob.type != 'MESH':
            continue
        name = ob.name
        deform = None
        if name.startswith('Capuz -'):
            deform = shape_hood
            if ob == hood:
                # On this baked shell slot 1 is the outward-facing surface.
                ob.data.materials[0] = shadow
                ob.data.materials[1] = lining
                ob.data.materials.append(pine)
                for poly in ob.data.polygons:
                    local = poly.center - HEAD
                    if poly.material_index == 1 and local.dot(FORWARD) > .085 + .22 * local.z:
                        poly.material_index = 2
            else:
                ob.data.materials[0] = moss
        elif name.startswith(('Capa longa', 'Capa -')):
            deform = shape_cape
            ob.data.materials[0] = shadow if ob == cape else lining
            if ob == cape:
                ob.data.materials[1] = lining
                ob.data.materials.append(pine)
                # Woven stripe follows the folds and is visible on either face.
                for poly in ob.data.polygons:
                    _, u = cape_coordinates(poly.center)
                    if 28 / 36 < u < 30 / 36:
                        poly.material_index = 2
        elif name.startswith('Gola'):
            deform = shape_mantle
            if name.startswith('Gola -'):
                ob.data.materials[0] = moss if name.endswith('1') else pine
            else:
                ob.data.materials[0] = lining if name.endswith('1') else shadow
        elif name.startswith(('Bracadeira de couro', 'Luva', 'Bota - cano', 'Aba da tunica')):
            ob.data.materials[0] = hide
        elif name.startswith(('Manga do braco', 'Dobra do cotovelo')):
            ob.data.materials[0] = lining
        elif name.startswith('Bota - pe'):
            # Bring the welt down onto the existing sole and flatten the toe.
            for vertex in ob.data.vertices:
                height = (vertex.co.z - .14) / .115
                vertex.co.z = .048 + height * (.207 if height > 0 else .041)
            ob.data.update()
        elif name.startswith('Flecha na aljava') and name.endswith(' - penas'):
            ob.data.materials[0] = moss
        if deform:
            for vertex in ob.data.vertices:
                vertex.co = deform(vertex.co)
            ob.data.update()
    return moss, pine


def add_face_wrap(scene, root, moss, pine):
    rig = scene.objects['Heroi - Rig']
    mask = scene.objects['Rosto coberto pela mascara']
    group = mask.users_collection[0]
    brow = dyed(mask, 'sombra do olhar', (57, 65, 44))
    amber = dyed(mask, 'olhos ambar', (176, 157, 89))
    mesh = Mesh()
    # A folded kerchief stands in front of the original mask. Its center ridge
    # tapers to the chin and the upper edge stays below the eyes.
    rows = [(2.78, .135, .13), (2.855, .215, .187), (2.935, .194, .219),
            (2.966, .225, .223), (3.035, .219, .224)]
    def point(row, angle):
        z, depth, radius = rows[row]
        nose = max(0, math.cos(angle)) ** 5
        pleat = .029 * math.sin(angle) * (1 if row > 2 else -.6)
        return (HEAD + FORWARD * (depth * math.cos(angle) + .055 * nose)
                + SIDE * (radius * math.sin(angle)) + UP * (z - HEAD.z + .035 * nose + pleat))
    for row in range(len(rows) - 1):
        for index in range(12):
            a, b = [-1.94 + 3.88 * i / 12 for i in (index, index + 1)]
            mesh.polygon([point(row, a), point(row + 1, a), point(row + 1, b), point(row, b)],
                         1 if row == 2 else 0)
    # Set the eyes back under the projecting brow, on the oval of the mask.
    def eye(side, across, z, lift):
        surface = math.sqrt(max(0, 1 - (across / .205) ** 2 - ((z - 2.995) / .285) ** 2))
        return HEAD + SIDE * (side * across) + FORWARD * (.175 * surface + lift) + UP * (z - HEAD.z)
    for side in (-1, 1):
        for contour, lift, material in [
            ([(.020, 3.087), (.040, 3.155), (.127, 3.174), (.173, 3.134), (.139, 3.096)], .015, 2),
            ([(.033, 3.109), (.075, 3.132), (.144, 3.139), (.107, 3.111), (.065, 3.103)], .027, 3),
            ([(.070, 3.118), (.076, 3.130), (.084, 3.127), (.081, 3.107)], .032, 2),
        ]:
            points = [eye(side, x, z, lift) for x, z in contour]
            mesh.polygon(points if side == 1 else points[::-1], material)
    ob = mesh.object('Vigia - lenco e olhar sob o capuz', group, [moss, pine, brow, amber], smooth=True)
    ob.parent = root
    ob.vertex_groups.new(name='Head').add(list(range(len(ob.data.vertices))), 1, 'REPLACE')
    ob.modifiers.new('Deformacao do heroi', 'ARMATURE').object = rig


def fit_drawing_sleeve(scene):
    # The rest mesh doubles back at the elbow. Following its rings keeps the
    # cuff on the forearm even where the two bones overlap in the rest pose.
    sleeve = scene.objects['Manga do braco da corda']
    data = sleeve.data
    wrist = scene.objects['Heroi - Rig'].data.bones['Hand.R'].head_local
    caps = [p for p in data.polygons if len(p.vertices) > 4]
    cuff = min(caps, key=lambda p: (p.center - wrist).length)
    neighbors = [set() for _ in data.vertices]
    for edge in data.edges:
        a, b = edge.vertices
        neighbors[a].add(b)
        neighbors[b].add(a)
    ring, visited = set(cuff.vertices), set()
    for weight in (1, 1, .97, .5, .03, 0, 0):
        for name, value in [('Forearm.R', weight), ('UpperArm.R', 1 - weight)]:
            sleeve.vertex_groups[name].add(list(ring), value, 'REPLACE')
        visited.update(ring)
        ring = {j for i in ring for j in neighbors[i]} - visited
    assert len(visited) == len(data.vertices)


def shape_bow(scene):
    wood = scene.objects['Arco longo - madeira curvada']
    ridge = scene.objects['Arco - laminacao externa']
    silver = dyed(ridge, 'fio de estanho', (126, 143, 132))
    ridge.data.materials[0] = silver
    wood.data.materials.append(silver)
    # Measure the saved stave. Widen only the outer face between the grip
    # wraps and the string contact, leaving the rigged endpoints in place.
    sections = []
    for i in range(65):
        z = 2.48 + (i / 32 - 1) * 1.74
        xs = [v.co.x for v in wood.data.vertices if abs(v.co.z - z) < .045]
        sections.append((min(xs) + max(xs)) / 2)
    for poly in wood.data.polygons:
        u = abs(poly.center.z - 2.48) / 1.74
        if .70 < u < .734:
            poly.material_index = 1
    for ob in (wood, ridge, scene.objects['Arco - filete interno']):
        for vertex in ob.data.vertices:
            p = vertex.co
            section = clamp(.5 + (p.z - 2.48) / 3.48) * 64
            i = min(63, int(section))
            center = sections[i] + (sections[i + 1] - sections[i]) * (section - i)
            u = abs(p.z - 2.48) / 1.74
            swell = math.sin(math.pi * clamp((u - .12) / .70)) ** .8
            p.x -= .067 * swell * clamp(.5 + (center - p.x) / .072)
            p.y += (p.y + .285) * swell * .60
        ob.data.update()


def pose_shot(scene):
    # The existing shot turns the shoulders side-on. Counter that yaw at the
    # head so the brow still points downrange as the string reaches the cheek.
    rig = scene.objects['Heroi - Rig']
    animation = rig.animation_data
    attack = bpy.data.actions['Heroi_Attack']
    tracks = [(track, track.mute) for track in animation.nla_tracks]
    for track, _ in tracks:
        track.mute = True
    animation.action = attack
    animation.action_slot = attack.slots[0]
    head = rig.pose.bones['Head']
    rest = head.bone.matrix_local.to_quaternion()
    nock = attack.pose_markers['Encaixar flecha'].frame
    fetch = attack.pose_markers['Buscar flecha'].frame
    release = attack.pose_markers['Disparo'].frame
    end = int(attack.frame_range.y)
    for frame in range(int(attack.frame_range.x), int(attack.frame_range.y) + 1):
        scene.frame_set(frame)
        # Lift the arrow to the cheek and clear the near edge of the mantle.
        # Both wrists, the bow and the nocked arrow share the same shift.
        blend = min(clamp((frame - fetch) / (nock - fetch)), clamp((end - frame) / (end - release)))
        blend = blend * blend * (3 - 2 * blend)
        if blend:
            delta = Vector((.12, -.22, .15)) * blend
            body = rig_tools['H']['Pose'](rig, {b.name: b.matrix for b in rig.pose.bones})
            changed = []
            for side in ('L', 'R'):
                upper, lower, hand = [name + '.' + side for name in ('UpperArm', 'Forearm', 'Hand')]
                shoulder = body.heads[upper]
                target = body.heads[hand] + delta
                pole = body.heads[lower] - shoulder
                if side == 'R':
                    pole += Vector((.05, -.15, .10)) * blend
                reached = body.limb(upper, lower, hand, shoulder, target, pole, body.rots[hand], .999999)
                assert (reached - target).length < .002, (frame, hand)
                changed.extend([upper, lower, hand])
            if frame < release:
                body.place('Arrow', body.heads['Arrow'] + delta, body.rots['Arrow'])
                changed.append('Arrow')
            rig_tools['key_selected'](body, changed, frame)
        pose = head.matrix.to_quaternion()
        look = pose @ rest.inverted() @ FORWARD
        turn = math.atan2(look.x * FORWARD.y - look.y * FORWARD.x,
                          look.x * FORWARD.x + look.y * FORWARD.y)
        local_up = pose.inverted() @ UP
        corrected = head.rotation_quaternion @ Quaternion(local_up, turn)
        corrected.make_compatible(head.rotation_quaternion)
        head.rotation_quaternion = corrected
        head.keyframe_insert(data_path='rotation_quaternion', frame=frame, group='Head')
    animation.action = None
    for track, muted in tracks:
        track.mute = muted


def main():
    source = Path(bpy.data.filepath)
    output = source.with_name('vigia_da_mata.blend')
    scene = bpy.data.scenes['Heroi Arqueiro - Vigia Sombrio']
    root = scene.objects['Heroi Arqueiro']
    if output == source or root.get('traje') == 'Vigia da Mata':
        raise ValueError('Use the previous hero as the input to this costume change.')
    moss, pine = dress(scene, root)
    add_face_wrap(scene, root, moss, pine)
    fit_drawing_sleeve(scene)
    shape_bow(scene)
    pose_shot(scene)
    root['traje'] = 'Vigia da Mata'
    scene['modelo'] = 'Vigia da Mata - heroi encapuzado com arco recurvo.'
    # Open on the drawn bow in the existing demonstration timeline.
    shot = scene.timeline_markers['DISPARO'].frame
    aim = bpy.data.actions['Heroi_Attack'].pose_markers['Tensao maxima'].frame
    scene.frame_set(shot + aim - 1)
    scene.camera.location = (-2.3, -9.5, 3.45)
    target = Vector((-.10, 0, 2.08))
    scene.camera.rotation_euler = (target - scene.camera.location).to_track_quat('-Z', 'Y').to_euler()
    scene.camera.data.dof.focus_distance = (target - scene.camera.location).length
    scene.camera.data.ortho_scale = 4.95
    scene.render.filepath = '//' + output.stem + '.png'
    for area in bpy.context.screen.areas:
        if area.type == 'VIEW_3D':
            view = area.spaces.active
            view.shading.type = 'SOLID'
            view.shading.color_type = 'MATERIAL'
            view.overlay.show_overlays = False
            view.region_3d.view_perspective = 'CAMERA'
            view.region_3d.view_camera_zoom = 12
    bpy.ops.wm.save_as_mainfile(filepath=str(output), compress=True)


if __name__ == '__main__':
    main()
