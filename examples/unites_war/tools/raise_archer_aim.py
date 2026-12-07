"""Raise the Vigia da Mata hero's shot so the arrow leaves the bow angled upwards.

blender -b examples/unites_war/assets/arqueiro_heroi/vigia_da_mata.blend \
  --python-exit-code 1 --python examples/unites_war/tools/raise_archer_aim.py [-- --output FILE]

Run after reanimate_archer_hero.py. The game launches the hero's arrows in an arc
at AIMED_ARROW_ANGLE_DEGREES (src/game/arrows.rs). At full draw the arms, head
and bow take the sculpted shooting pose relative to the chest: shoulders, bow arm
and arrow on one straight line, the string hand at the cheek. The aim is raised
by bending at the waist (spine and chest), keeping that line intact, until the
arrow points at the game's elevation as seen by the sprite camera. Drawing and
recovery blend the saved arms into and out of that pose. Legs, timing and
markers are kept. Prints the arrow tip at release for HERO_ARROW_RELEASE
(src/game/mod.rs). Without --output the source file is overwritten in place.
"""

import argparse
import json
import math
import runpy
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
R = runpy.run_path(str(HERE / 'reanimate_archer_hero.py'), run_name='hero_reanimation')
H = R['H']
Pose, bake, activate, interpolate = H['Pose'], H['bake'], H['activate'], H['interpolate']
V = Vector
ANGLE = 15.0               # keep equal to AIMED_ARROW_ANGLE_DEGREES
SPINE_SHARE = .5           # part of the bend taken below the chest
SCREEN_RIGHT = R['SCREEN_RIGHT']
AIM_KEYS = R['AIM_KEYS']
BODY_HEIGHT = R['BODY_HEIGHT']
HERO_HEIGHT_PX = 49.0      # HERO_SIZE.y in the game
FULL_DRAW = 19             # 'Tensao maxima'
RELEASE = 21               # last frame with the arrow on the string
SETTLE = 27                # the string hand starts lowering after the follow-through
LEGS = ('Root', 'Pelvis', 'Thigh.L', 'Thigh.R', 'Shin.L', 'Shin.R', 'Foot.L', 'Foot.R')
UPPER = ('Spine', 'Chest', 'Neck', 'Head')


def screen_elevation(direction):
    return math.degrees(math.atan2(direction.z, direction.dot(SCREEN_RIGHT)))


def bone_direction(matrix, bone):
    turn = matrix.to_3x3().normalized() @ bone.matrix_local.to_3x3().inverted()
    return (turn @ (bone.tail_local - bone.head_local)).normalized()


def bend_for_angle(direction):
    """Axis and angle of the waist bend that brings a level arrow to ANGLE on screen."""
    flat = V((direction.x, direction.y, 0)).normalized()
    axis = flat.cross(V((0, 0, 1))).normalized()
    low, high = -.5, 1.2
    for _ in range(60):
        mid = (low + high) / 2
        if screen_elevation(Matrix.Rotation(mid, 3, axis) @ direction) < ANGLE:
            low = mid
        else:
            high = mid
    return axis, (low + high) / 2


def place_matrix(p, name, matrix):
    p.place(name, matrix.translation, matrix.to_3x3() @ p.bones[name].matrix_local.to_3x3().inverted())


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--output', type=Path)
    args = parser.parse_args(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else [])
    source = Path(bpy.data.filepath)
    scene = bpy.data.scenes['Heroi Arqueiro - Vigia Sombrio']
    bpy.context.window.scene = scene
    root, rig = scene.objects['Heroi Arqueiro'], scene.objects['Heroi - Rig']
    assert root.get('locomotion_revision'), 'Run reanimate_archer_hero.py first.'
    assert not root.get('aim_raise_revision'), 'The shot is already raised; edit Heroi_Attack directly.'
    tracks = []
    for track in list(rig.animation_data.nla_tracks):
        tracks.append((track.name, track.mute, [(s.name, s.action.name, s.frame_start, s.repeat, s.extrapolation)
                                                for s in track.strips]))
        rig.animation_data.nla_tracks.remove(track)
    activate(rig, None)
    old = bpy.data.actions['Heroi_Attack']
    saved = R['sample'](scene, rig, old)
    props = {k: old[k] for k in old.keys()}
    markers = [(m.name, m.frame) for m in old.pose_markers]
    old.name += '_anterior'
    limbs = R['Limbs'](rig)
    bones = rig.data.bones
    rest = {b.name: b.matrix_local.copy() for b in bones}
    arrow = bones['Arrow']
    # In the sculpt the arrow is level; bend the waist about the horizontal
    # axis across it.
    axis, angle = bend_for_angle(bone_direction(rest['Arrow'], arrow))
    straight = limbs.rest_poles['armL']
    # The saved draw stops short of the sculpt: the string hand ended in front
    # of the chin with its elbow bent forward. Lengthen the draw, in the bow
    # hand's frame, in proportion to how far the string is pulled.
    pulled = ('BowString', 'BowTop', 'BowBottom', 'Hand.R')

    def on_bow(f, name):
        return saved[f - 1]['Hand.L'].inverted() @ saved[f - 1][name]
    brace = on_bow(1, 'BowString').translation
    drawn = on_bow(FULL_DRAW, 'BowString').translation
    extend = {n: (rest['Hand.L'].inverted() @ rest[n]).translation - on_bow(FULL_DRAW, n).translation for n in pulled}

    def draw(f):
        along = drawn - brace
        return max(0, min(1, (on_bow(f, 'BowString').translation - brace).dot(along) / along.length_squared))

    def held(f, name):
        """Placement on the bow hand with the full sculpted draw."""
        # After the release the string snaps back, but the hand stays at the
        # cheek through the follow-through and drops the extra draw as it lowers.
        amount = draw(f)
        if name == 'Hand.R' and f > RELEASE:
            amount = 1 - H['smooth']((f - SETTLE) / 3)
        matrix = on_bow(f, name).copy()
        matrix.translation += extend[name] * amount
        return matrix

    def shot_pose(f, source):
        """The sculpted shooting pose on the saved legs, bent at the waist."""
        q = Pose(rig, source)
        chest_turn = Matrix.Rotation(angle, 3, axis)
        q.child('Spine', Matrix.Rotation(angle * SPINE_SHARE, 3, axis))
        for name in ('Chest', 'Neck', 'Head'):
            q.child(name, chest_turn)
        frame = q.targets['Chest'] @ rest['Chest'].inverted()
        for name in ('Clavicle.L', 'UpperArm.L', 'Forearm.L', 'Hand.L', 'Clavicle.R', 'UpperArm.R', 'Forearm.R'):
            place_matrix(q, name, frame @ rest[name])
        place_matrix(q, 'Hand.R', q.targets['Hand.L'] @ held(f, 'Hand.R'))
        return q

    def pose(frame):
        source = saved[frame - 1]
        s = Pose(rig, source)
        weight = interpolate(AIM_KEYS, frame)[0]
        aim = shot_pose(frame, source)
        p = Pose(rig, source)
        for name in UPPER:
            p.child(name, s.rots[name].to_quaternion().slerp(aim.rots[name].to_quaternion(), weight).to_matrix())
        turn = p.rots['Chest'] @ s.rots['Chest'].transposed()
        for name in ('CapeTop', 'CapeHem'):
            p.child(name, turn @ s.rots[name])
        for side in 'LR':
            hand, elbow = 'Hand.' + side, 'Forearm.' + side
            target = s.heads[hand].lerp(aim.heads[hand], weight)
            if side == 'L':
                # Straight bow arm: carry its roll rather than a bend direction.
                pole = (s.rots['UpperArm.L'] @ straight).lerp(aim.rots['UpperArm.L'] @ straight, weight)
            else:
                joint = s.heads[elbow].lerp(aim.heads[elbow], weight)
                shoulder = p.heads['Chest'] + p.rots['Chest'] @ (bones['UpperArm.R'].head_local - bones['Chest'].head_local)
                reach = target - shoulder
                pole = (joint - shoulder) - reach * ((joint - shoulder).dot(reach) / reach.length_squared)
            rot = s.rots[hand].to_quaternion().slerp(aim.rots[hand].to_quaternion(), weight).to_matrix()
            limbs.arm(p, side, target, pole, rot)
        # Bow, string and nocked arrow ride with the hands that hold them.
        for name in ('BowString', 'BowTop', 'BowBottom'):
            matrix = on_bow(frame, name).copy()
            matrix.translation = matrix.translation.lerp(held(frame, name).translation, weight)
            place_matrix(p, name, p.targets['Hand.L'] @ matrix)
        if 10 <= frame <= RELEASE:
            R['carry'](p, source, ['Arrow'], 'BowString')
        elif 5 <= frame < 10:
            R['carry'](p, source, ['Arrow'], 'Hand.R')
        return p

    attack = bake(scene, rig, 'Heroi_Attack', len(saved), pose, markers)
    for key, value in props.items():
        attack[key] = value
    frames = R['sample'](scene, rig, attack)
    drift = max((f[n].translation - s[n].translation).length for f, s in zip(frames, saved) for n in LEGS)
    seam = max(abs(a[i][j] - frames[-1][n][i][j]) for n, a in frames[0].items() for i in range(4) for j in range(4))
    assert drift < 1e-3 and seam < 2e-4, (drift, seam)
    before = screen_elevation(bone_direction(saved[FULL_DRAW - 1]['Arrow'], arrow))
    after = screen_elevation(bone_direction(frames[FULL_DRAW - 1]['Arrow'], arrow))
    assert abs(after - ANGLE) < .5, after
    # The string hand stays on the string while the arrow is nocked.
    string_gap = max(abs((f['Hand.R'].translation - f['BowString'].translation).length
                         - (s['Hand.R'].translation - s['BowString'].translation).length)
                     for f, s in zip(frames[12:RELEASE], saved[12:RELEASE]))
    assert string_gap < .02, ('string hand left the string', string_gap)
    # At full draw the arms hold the sculpted line relative to the chest.
    full = frames[FULL_DRAW - 1]
    chest = full['Chest'] @ rest['Chest'].inverted()
    errors = {n: (full[n].translation - (chest @ rest[n]).translation).length
              for n in ('UpperArm.L', 'Forearm.L', 'Hand.L', 'UpperArm.R', 'Forearm.R', 'Hand.R')}
    sculpt = max(errors.values())
    # The bow arm is straight to within 0.02 in the sculpt; its elbow may sit
    # that far to the other side of the line (well under a pixel in the sprite).
    assert sculpt < .04, ('full draw drifted from the sculpted arms', errors)

    # Arrow tip at release, in game units from the hero's centre (y down).
    activate(rig, attack)
    scene.frame_set(RELEASE)
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    tips = []
    for ob in root.children_recursive:
        if ob.type == 'MESH' and ob.name.startswith('Flecha armada'):
            evaluated = ob.evaluated_get(graph)
            mesh = evaluated.to_mesh()
            tips.extend(rig.matrix_world.inverted() @ evaluated.matrix_world @ v.co for v in mesh.vertices)
            evaluated.to_mesh_clear()
    activate(rig, None)
    assert tips, 'No nocked arrow mesh found'
    tip = max(tips, key=lambda p: p.dot(SCREEN_RIGHT))
    pixels = HERO_HEIGHT_PX / BODY_HEIGHT
    release = [tip.dot(SCREEN_RIGHT) * pixels, HERO_HEIGHT_PX / 2 - tip.z * pixels]

    bpy.data.actions.remove(old)
    activate(rig, None)
    for name, mute, strips in tracks:
        track = rig.animation_data.nla_tracks.new()
        track.name, track.mute = name, mute
        for strip_name, action_name, start, repeat, extrapolation in strips:
            action = attack if action_name == 'Heroi_Attack' else bpy.data.actions[action_name]
            strip = track.strips.new(strip_name, int(start), action)
            strip.repeat, strip.extrapolation = repeat, extrapolation
    rig.hide_set(True)
    root['aim_raise_revision'] = 2
    root['mira_do_disparo'] = f'Pose esculpida em T, inclinada na cintura: flecha a {ANGLE:.0f} graus na tela.'
    output = args.output or source
    bpy.ops.wm.save_as_mainfile(filepath=str(output))
    print('HERO_AIM_RAISED', json.dumps({'before_degrees': before, 'after_degrees': after,
                                         'bend_degrees': math.degrees(angle), 'release_px': release,
                                         'string_gap': string_gap, 'sculpt_error': sculpt,
                                         'output': str(output)}), flush=True)


if __name__ == '__main__':
    main()
