"""Rig and animate the dark spider for the game: idle, walk, bite and death.

blender -b assets/goblin_saqueador/source.blend --python-exit-code 1 --python tools/animate_spider.py

The source file is only read. The spider scene is saved alone, with a simple
rig and the actions Aranha_Idle, Aranha_Run, Aranha_Attack and Aranha_Death, as
assets/aranha/aranha.blend; edit that file to refine the motion, then run
tools/export_spider.py. Every leg is one rigid mesh hung from its hip, so the
script keeps the feet that should rest on the ground there by turning each
leg about its hip, frame by frame.
"""

import math
from pathlib import Path

import bpy
from mathutils import Vector as V

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / 'assets/aranha/aranha.blend'
SCENE = 'Aranha - Dark'
CONTROL = 'Aranha - Controle do modelo'
SIDES = {'Esquerda': ('L', 'Esquerdo', -1), 'Direita': ('R', 'Direito', 1)}
LEGS = [(side, i) for side in SIDES for i in range(1, 5)]
GROUND = .07


def leg_bone(side, i):
    return f'Perna.{SIDES[side][0]}.{i:02}'


def keep_only_spider():
    scene = bpy.data.scenes[SCENE]
    bpy.context.window.scene = scene
    for other in [s for s in bpy.data.scenes if s != scene]:
        bpy.data.scenes.remove(other)
    for action in list(bpy.data.actions):
        bpy.data.actions.remove(action)
    bpy.data.orphans_purge(do_recursive=True)
    bpy.context.view_layer.update()
    return scene


def build_rig(scene):
    control = bpy.data.objects[CONTROL]
    objects = {o.name: o for o in control.children}
    arm = bpy.data.armatures.new('Aranha rig')
    rig = bpy.data.objects.new('Aranha rig', arm)
    scene.collection.objects.link(rig)
    rig.parent = control
    rig.show_in_front = True
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode='EDIT')

    def bone(name, head, tail, parent=None):
        b = arm.edit_bones.new(name)
        b.head, b.tail, b.roll = V(head), V(tail), 0
        if parent:
            b.parent = arm.edit_bones[parent]
        return b

    # The body pivots between the head and the abdomen; it points forward (-Y).
    bone('Corpo', (0, .05, 1.3), (0, -.6, 1.3))
    bone('Abdomen', (0, .1, 1.42), (0, 1.7, 1.5), 'Corpo')
    for side, (s, word, sign) in SIDES.items():
        bone(f'Presa.{s}', (sign * .25, -1.25, 1.15), (sign * .29, -1.72, .66), 'Corpo')
        bone(f'Pedipalpo.{s}', (sign * .4, -.98, 1.22), (sign * .49, -1.3, 1.08), 'Corpo')
    for side, i in LEGS:
        hip = objects[f'Quadril {side} {i:02}'].matrix_world.translation
        foot = lowest_point(objects[f'Perna {side} {i:02}'])
        out = V((foot.x - hip.x, foot.y - hip.y, 0)).normalized()
        # Horizontal bones with no roll: local X lifts the leg, local Z swings it.
        bone(leg_bone(side, i), hip, hip + out * .7, 'Corpo')
    bpy.ops.object.mode_set(mode='OBJECT')

    def parent(ob, bone_name):
        world = ob.matrix_world.copy()
        ob.parent, ob.parent_type, ob.parent_bone = rig, 'BONE', bone_name
        bpy.context.view_layer.update()
        ob.matrix_world = world

    for name, ob in objects.items():
        if ob == rig or ob.type != 'MESH':
            continue
        words = name.split()
        if words[0] in ('Perna', 'Articulacao'):
            target = leg_bone(words[1], int(words[2]))
        elif name.startswith('Espinho da perna'):
            target = leg_bone('Esquerda' if words[3] == 'Esquerdo' else 'Direita', int(words[4]))
        elif words[0] in ('Presa', 'Pedipalpo'):
            target = f'{words[0]}.{"L" if words[1] == "Esquerdo" else "R"}'
        elif words[0] in ('Abdomen', 'Faixa', 'Marca') or name.startswith('Espinho dorsal'):
            target = 'Abdomen'
        else:
            target = 'Corpo'
        parent(ob, target)
    for pb in rig.pose.bones:
        pb.rotation_mode = 'XYZ'
    return rig, objects


def lowest_point(ob):
    return min((ob.matrix_world @ v.co for v in ob.data.vertices), key=lambda p: p.z)


class Animator:
    def __init__(self, scene, rig, objects):
        self.scene, self.rig = scene, rig
        # Each foot is the leg's lowest vertex at rest, in the leg's own space.
        self.feet = {}
        for side, i in LEGS:
            leg = objects[f'Perna {side} {i:02}']
            foot = min(leg.data.vertices, key=lambda v: (leg.matrix_world @ v.co).z)
            self.feet[(side, i)] = (leg, foot.co.copy())

    def foot_y(self, side, i):
        leg, co = self.feet[(side, i)]
        return (leg.matrix_world @ co).y

    def foot_z(self, side, i):
        leg, co = self.feet[(side, i)]
        return (leg.matrix_world @ co).z

    def action(self, name, frames):
        action = bpy.data.actions.new(name)
        action.use_fake_user = True
        self.rig.animation_data_create()
        self.rig.animation_data.action = action
        if hasattr(self.rig.animation_data, 'action_slot') and action.slots:
            self.rig.animation_data.action_slot = action.slots[0]
        action.frame_range = (1, frames)
        action.use_frame_range = True
        return action

    def pose(self, frame, body=(0, 0, 0), body_turn=(0, 0, 0), abdomen=(0, 0, 0), fangs=0.0, palps=0.0,
             legs=None, planted=()):
        """Key one frame. legs maps (side, i) to (lift, swing) in radians;
        planted legs get their lift solved so the foot touches the ground."""
        pb = self.rig.pose.bones
        legs = legs or {}
        pb['Corpo'].location = V(body)
        pb['Corpo'].rotation_euler = body_turn
        pb['Abdomen'].rotation_euler = abdomen
        for s, sign in (('L', -1), ('R', 1)):
            pb[f'Presa.{s}'].rotation_euler = (0, 0, -sign * fangs)
            pb[f'Pedipalpo.{s}'].rotation_euler = (palps, 0, 0)
        for key in LEGS:
            lift, swing = legs.get(key, (0, 0))
            bone = pb[leg_bone(*key)]
            bone.rotation_euler = (lift, 0, swing)
        bpy.context.view_layer.update()
        for key in planted:
            self.plant(pb[leg_bone(*key)], key)
        for bone in pb:
            bone.keyframe_insert('location', frame=frame)
            bone.keyframe_insert('rotation_euler', frame=frame)

    def plant(self, bone, key):
        lo, hi = -1.2, 1.2
        for _ in range(30):
            mid = (lo + hi) / 2
            bone.rotation_euler.x = mid
            bpy.context.view_layer.update()
            if self.foot_z(*key) < GROUND:
                lo = mid
            else:
                hi = mid
        bone.rotation_euler.x = (lo + hi) / 2
        bpy.context.view_layer.update()


def smooth(t):
    return t * t * (3 - 2 * t)


def keys(points, frame):
    """Interpolate a list of (frame, value) with smoothstep easing."""
    for (f0, a), (f1, b) in zip(points, points[1:]):
        if f0 <= frame <= f1:
            t = smooth((frame - f0) / (f1 - f0))
            if isinstance(a, tuple):
                return tuple(x + (y - x) * t for x, y in zip(a, b))
            return a + (b - a) * t
    return points[-1][1]


def animate_idle(anim):
    action = anim.action('Aranha_Idle', 61)
    for f in range(1, 62, 2):
        phase = (f - 1) / 60 * 2 * math.pi
        legs = {}
        # The front pair tastes the air in turn.
        for side, offset in (('Esquerda', 0), ('Direita', math.pi)):
            lift = max(0, math.sin(phase + offset)) ** 2 * .32
            legs[(side, 1)] = (lift, .06 * math.sin(phase + offset))
        planted = [k for k in LEGS if k[1] != 1]
        anim.pose(f, body=(0, 0, .035 * math.sin(phase * 2)), body_turn=(.03 * math.sin(phase), 0, 0),
                  abdomen=(.05 * math.sin(phase * 2 + 1), 0, .03 * math.sin(phase)),
                  fangs=.08 + .08 * math.sin(phase * 3), palps=.25 * math.sin(phase * 2),
                  legs=legs, planted=planted)
    return action


def animate_run(anim):
    """A walk in two alternating groups of four legs; the frame after the
    last repeats the first. Stance feet are kept on the ground."""
    cycle, swing = 24, .22
    action = anim.action('Aranha_Run', cycle + 1)
    groups = {('Esquerda', 1): 0, ('Direita', 2): 0, ('Esquerda', 3): 0, ('Direita', 4): 0,
              ('Direita', 1): .5, ('Esquerda', 2): .5, ('Direita', 3): .5, ('Esquerda', 4): .5}
    stance_start = {}
    for f in range(1, cycle + 2):
        t = (f - 1) / cycle
        legs, planted = {}, []
        for (side, i), offset in groups.items():
            phase = (t + offset) % 1
            # Forward is +Z on the left legs and -Z on the right ones.
            sign = 1 if side == 'Esquerda' else -1
            if phase < .5:
                legs[(side, i)] = (0, sign * swing * (1 - 4 * phase))
                planted.append((side, i))
            else:
                up = math.sin(math.pi * (phase - .5) * 2)
                legs[(side, i)] = (.3 * up, sign * swing * (4 * (phase - .5) - 1))
        bob = .035 * abs(math.cos(2 * math.pi * t))
        anim.pose(f, body=(0, 0, bob), body_turn=(0, .04 * math.sin(2 * math.pi * t), 0),
                  abdomen=(.04 * math.sin(4 * math.pi * t), 0, .05 * math.sin(2 * math.pi * t)),
                  fangs=.08, palps=.2 * math.sin(4 * math.pi * t), legs=legs, planted=planted)
        if f in (1, cycle // 2 + 1):
            stance_start[f] = anim.foot_y('Esquerda', 2)
    # Each foot slides back one stride while it carries the body, and the
    # body walks two strides per cycle. The game times the cycle to its speed.
    stride = abs(stance_start[cycle // 2 + 1] - stance_start[1])
    action['stride_height_ratio'] = 2 * stride / 2.34
    return action


def animate_attack(anim):
    # Rear up, then strike forward and down; the bite lands on frame 16.
    end, hit = 31, 16
    action = anim.action('Aranha_Attack', end)
    # Corpo's local Y points forward (-Y in the model), so +Y lunges ahead.
    body = [(1, (0, 0, 0)), (10, (0, -.25, .18)), (hit, (0, .5, -.12)), (21, (0, .4, -.08)), (end, (0, 0, 0))]
    pitch = [(1, 0), (10, .32), (hit, -.14), (21, -.1), (end, 0)]
    front = [(1, 0), (10, .95), (hit, -.05), (21, 0), (end, 0)]
    second = [(1, 0), (10, .35), (hit, 0), (end, 0)]
    fangs = [(1, .05), (10, .55), (hit - 1, .55), (hit + 1, -.12), (24, -.05), (end, .05)]
    for f in sorted({*range(1, end + 1), hit}):
        legs = {(s, 1): (keys(front, f), .25 * keys(front, f)) for s in SIDES}
        legs.update({(s, 2): (keys(second, f), 0) for s in SIDES})
        planted = [k for k in LEGS if k[1] in (3, 4)]
        if f >= hit:
            planted += [k for k in LEGS if k[1] in (1, 2) and keys(front, f) < .1]
        anim.pose(f, body=keys(body, f), body_turn=(keys(pitch, f), 0, 0),
                  abdomen=(-.6 * keys(pitch, f), 0, 0), fangs=keys(fangs, f), palps=keys(fangs, f) * .8,
                  legs=legs, planted=planted)
    action.pose_markers.new('Impacto').frame = hit
    return action


def animate_death(anim):
    # Recoil, the legs give way and the body drops flat on frame 15, then the
    # legs curl up over the back, twitch and go still.
    end, land = 46, 15
    action = anim.action('Aranha_Death', end)
    body = [(1, (0, 0, 0)), (6, (0, -.18, .1)), (land, (0, -.05, -.6)), (end, (0, -.05, -.6))]
    pitch = [(1, 0), (6, .3), (land, -.06), (end, -.02)]
    tilt = [(1, 0), (land, 0), (30, .22), (end, .2)]
    front = [(1, 0), (6, .7), (11, .1)]
    curl = [(land, 0), (24, .55), (34, .95), (end, 1.0)]
    fangs = [(1, .05), (6, .6), (land, .3), (end, -.1)]
    rest = {}
    for f in sorted({*range(1, end + 1), land}):
        common = dict(body=keys(body, f), body_turn=(keys(pitch, f), keys(tilt, f), 0),
                      abdomen=(-.12 * (f >= land), 0, 0), fangs=keys(fangs, f), palps=-.5 * (f >= land))
        if f <= land:
            legs = {(s, 1): (keys(front, f), 0) for s in SIDES}
            planted = [k for k in LEGS if k[1] != 1 or f >= 11]
            anim.pose(f, legs=legs, planted=planted, **common)
            if f == land:
                rest = {k: anim.rig.pose.bones[leg_bone(*k)].rotation_euler.x for k in LEGS}
            continue
        twitch = .14 * math.sin(f * 2.1) * max(0, 1 - abs(f - 36) / 8)
        legs = {}
        for side, i in LEGS:
            sign = 1 if (i + (side == 'Direita')) % 2 else -1
            # Swing toward the middle pair while lifting, folding over the body.
            legs[(side, i)] = (rest[(side, i)] + keys(curl, f) + sign * twitch,
                               -.18 * (i - 2.5) * keys(curl, f))
        anim.pose(f, legs=legs, **common)
    action.pose_markers.new('Impacto').frame = land
    return action


def main():
    scene = keep_only_spider()
    rig, objects = build_rig(scene)
    anim = Animator(scene, rig, objects)
    actions = [animate_idle(anim), animate_run(anim), animate_attack(anim), animate_death(anim)]
    for action in actions:
        for fc in action.fcurves if hasattr(action, 'fcurves') else ():
            for k in fc.keyframe_points:
                k.interpolation = 'LINEAR'
    rig.animation_data.action = actions[0]
    if hasattr(rig.animation_data, 'action_slot') and actions[0].slots:
        rig.animation_data.action_slot = actions[0].slots[0]
    scene.frame_start, scene.frame_end = 1, 61
    scene.render.fps = 30
    OUT.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT), copy=True, compress=True)
    print('SPIDER_SAVED', OUT, [a.name for a in actions], flush=True)


if __name__ == '__main__':
    main()
