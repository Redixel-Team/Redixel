"""Rework the Vigia da Mata hero's run and arm poses on the saved, dressed model.

blender -b examples/unites_war/assets/arqueiro_heroi/vigia_da_mata.blend \
  --python-exit-code 1 --python examples/unites_war/tools/reanimate_archer_hero.py [-- --output FILE]

The mesh, weights, costume and bow stay as saved. Heroi_Run is rebuilt as an upright
run facing downrange; Heroi_Idle gets relaxed arms (the string hand no longer rests
on the hip) and Heroi_Attack eases from and back to that idle. The full-draw frames
keep their saved arm positions. Every limb is solved with an explicit bend plane, so
elbows, knees and gloves do not twist as the old shortest-arc rotations did.
Without --output the source file is overwritten in place; keep a copy first.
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
H = runpy.run_path(str(HERE / 'animate_goblin_units.py'), run_name='animation_helpers')
Pose, bake, activate = H['Pose'], H['bake'], H['activate']
rotation, smooth, interpolate = H['rotation'], H['smooth'], H['interpolate']
V = Vector
BODY_HEIGHT = 3.42
REVISION = 1

# Run cycle, in the body's own frame (front is -Y before the yaw below).
RUN_FRAMES = 33            # 32-frame loop; the exporter keeps every other frame
RUN_YAW = -1.32            # turns the chest downrange while the hood stays readable
HEAD_TURN = .14            # small turn of the downrange-facing hood toward the viewer
FOOT_FRONT, FOOT_BACK = .34, .54
STANCE = .34               # share of the cycle with the foot on the ground
LIFT = .50
ANKLE = .22
# Old attack timeline (refine_archer_hero.py): aim weight per frame.
AIM_KEYS = [(1, 0), (5, .18), (10, .88), (13, 1), (25, 1), (28, .88), (32, .32), (37, 0)]
# The screen's right in rig space for the exporter camera (mirrored, yawed root).
SCREEN_RIGHT = V((-.894, .447, 0)).normalized()


def frame_matrix(direction, pole):
    d = direction.normalized()
    e = (pole - d * pole.dot(d)).normalized()
    return Matrix((d, e, d.cross(e))).transposed()


class Limbs:
    """Two-bone solver with a fixed bend plane: the rest pole maps onto the target pole."""

    def __init__(self, rig):
        bones = rig.data.bones
        self.bones = bones
        self.rest_poles = {}
        for side in 'LR':
            s, e, w = (bones[n + side].head_local for n in ('UpperArm.', 'Forearm.', 'Hand.'))
            bend = (e - s) - (w - s) * ((e - s).dot(w - s) / (w - s).length_squared)
            # The bow arm is straight in the sculpt; its elbow point is taken as backwards.
            self.rest_poles['arm' + side] = V((0, 1, 0)) if bend.length < .08 else bend.normalized()
            self.rest_poles['leg' + side] = V((0, -1, 0))

    def solve(self, p, upper, lower, effector, start, end, pole, rest_pole, end_rot, reach=.999999):
        start, end, pole = V(start), V(end), V(pole)
        a, b = self.bones[upper].length, self.bones[lower].length
        delta = end - start
        distance = max(1e-4, min(delta.length, (a + b) * reach))
        end = start + delta.normalized() * distance
        direction = delta.normalized()
        bend = (pole - direction * pole.dot(direction)).normalized()
        along = (a * a - b * b + distance * distance) / (2 * distance)
        joint = start + direction * along + bend * math.sqrt(max(0, a * a - along * along))
        for name, head, tail in [(upper, start, joint), (lower, joint, end)]:
            bone = self.bones[name]
            rest = frame_matrix(bone.tail_local - bone.head_local, rest_pole)
            p.place(name, head, frame_matrix(tail - head, bend) @ rest.transposed())
        p.place(effector, end, end_rot(p.rots[lower]) if callable(end_rot) else end_rot)
        return end, joint

    def arm(self, p, side, wrist, pole, hand_rot):
        clavicle = 'Clavicle.' + side
        p.child(clavicle, p.rots['Chest'])
        shoulder = p.heads[clavicle] + p.rots[clavicle] @ (
            self.bones['UpperArm.' + side].head_local - self.bones[clavicle].head_local)
        return self.solve(p, 'UpperArm.' + side, 'Forearm.' + side, 'Hand.' + side,
                          shoulder, wrist, pole, self.rest_poles['arm' + side], hand_rot)

    def leg(self, p, side, ankle, pole, foot_rot):
        thigh = 'Thigh.' + side
        hip = p.heads['Pelvis'] + p.rots['Pelvis'] @ (
            self.bones[thigh].head_local - self.bones['Pelvis'].head_local)
        return self.solve(p, thigh, 'Shin.' + side, 'Foot.' + side, hip, ankle, pole,
                          self.rest_poles['leg' + side], foot_rot)


def bow_hand(axis, string=None):
    """Hand rotation standing the bow along axis.

    With string, the string side faces that way (rest: +X), showing the bow's curve.
    Without it, the glove keeps the forearm's roll.
    """
    axis = V(axis).normalized()
    if string is not None:
        turn = frame_matrix(axis, V(string)) @ frame_matrix(V((0, 0, 1)), V((1, 0, 0))).transposed()
        return lambda forearm: turn
    def rot(forearm):
        current = forearm @ V((0, 0, 1))
        return current.rotation_difference(axis).to_matrix() @ forearm
    return rot


def sample(scene, rig, action):
    activate(rig, action)
    frames = []
    for frame in range(1, int(action.frame_range[1]) + 1):
        scene.frame_set(frame)
        bpy.context.view_layer.update()
        frames.append({pb.name: pb.matrix.copy() for pb in rig.pose.bones})
    activate(rig, None)
    return frames


def carry(p, source, names, parent):
    """Keep bones in their sampled placement relative to a (moved) parent."""
    old = source[parent]
    new = p.targets[parent]
    for name in names:
        matrix = new @ old.inverted() @ source[name]
        p.place(name, matrix.translation, matrix.to_3x3().normalized() @ p.bones[name].matrix_local.to_3x3().inverted())


def body_point(p, bone, offset):
    return p.heads[bone] + p.rots[bone] @ V(offset)


# -- Idle -------------------------------------------------------------------
# Offsets from each shoulder in the chest's frame: a relaxed string hand by the
# thigh and the bow held low, its upper limb leaning downrange.
IDLE = {
    'R': {'wrist': V((.20, -.24, -.78)), 'pole': V((.35, .85, -.25))},
    'L': {'wrist': V((-.40, -.44, -.64)), 'pole': V((-.18, .90, -.40)),
          'bow': V((-.62, -.12, 1)), 'string': V((1, 0, .62))},
}


def idle_arms(p, limbs):
    targets = {}
    for side in 'LR':
        spec = IDLE[side]
        shoulder = body_point(p, 'Chest', limbs.bones['UpperArm.' + side].head_local - limbs.bones['Chest'].head_local)
        wrist = shoulder + p.rots['Chest'] @ spec['wrist']
        pole = p.rots['Chest'] @ spec['pole']
        hand = (bow_hand(p.rots['Chest'] @ spec['bow'], p.rots['Chest'] @ spec['string'])
                if side == 'L' else (lambda f: f))
        targets[side] = (wrist, pole, hand)
    return targets


def rebuild_idle(rig, limbs, old):
    relaxed = old[0]

    def pose(frame):
        source = old[frame - 1]
        p = Pose(rig, source)
        for side, (wrist, pole, hand) in idle_arms(p, limbs).items():
            limbs.arm(p, side, wrist, pole, hand)
        carry(p, relaxed, ['BowTop', 'BowBottom', 'BowString'], 'Hand.L')
        return p
    return pose


# -- Attack -----------------------------------------------------------------
def string_hand_weight(frame):
    # The string hand leaves for the quiver at once and returns after the follow-through.
    if frame <= 5:
        return 1 - smooth((frame - 1) / 4)
    if frame >= 27:
        return smooth((frame - 27) / 10)
    return 0


def rebuild_attack(rig, limbs, old, old_idle, new_idle):
    """Ease the saved shot from and back to the new idle arms.

    The saved attack starts and ends on the old idle pose (string hand on the
    hip). The bow hand keeps its saved path, shifted by the idle change. The
    string hand blends straight, in the chest's frame, between the new idle and
    the saved pose where it leaves for the quiver (frame 5) or settles after
    the follow-through (frame 27), so no trace of the old hip pose remains.
    """
    before_idle = Pose(rig, old_idle[0])
    poles = {s: target[1] for s, target in idle_arms(new_idle, limbs).items()}
    shift = {s: new_idle.heads['Hand.' + s] - before_idle.heads['Hand.' + s] for s in 'LR'}
    turn = {s: new_idle.rots['Hand.' + s].to_quaternion() @ before_idle.rots['Hand.' + s].to_quaternion().inverted()
            for s in 'LR'}

    def string_hand(p):
        """String hand, elbow and hand rotation in the chest's frame."""
        chest, base = p.rots['Chest'].transposed(), p.heads['Chest']
        return (chest @ (p.heads['Hand.R'] - base), chest @ (p.heads['Forearm.R'] - base),
                (chest @ p.rots['Hand.R']).to_quaternion())
    anchors = {frame: string_hand(Pose(rig, old[frame - 1])) for frame in (5, 27)}
    relaxed = string_hand(new_idle)

    def pose(frame):
        source = old[frame - 1]
        p = Pose(rig, source)
        aim = interpolate(AIM_KEYS, frame)[0]
        weights = {'L': 1 - aim, 'R': string_hand_weight(frame)}
        before = {n: p.targets[n].copy() for n in ('Hand.L', 'Hand.R')}
        for side in 'LR':
            w = weights[side]
            target = p.heads['Hand.' + side] + shift[side] * w
            if side == 'L':
                # The bow arm is nearly straight; keep the roll the saved pose gives it.
                pole = p.rots['UpperArm.L'] @ limbs.rest_poles['armL']
                pole = pole.lerp(poles['L'], w)
            elif w > 0:
                # Blend hand and elbow places, not bend directions: blending the
                # directions swung the elbow through the face.
                hand, elbow, rot = anchors[5 if frame <= 5 else 27]
                chest, base = p.rots['Chest'], p.heads['Chest']
                target = base + chest @ hand.lerp(relaxed[0], w)
                # The elbow tucks in ahead of the hand, as when lowering an arm.
                elbow = base + chest @ elbow.lerp(relaxed[1], 1 - (1 - w) ** 2.5)
                shoulder = p.heads['UpperArm.R']
                reach = target - shoulder
                pole = (elbow - shoulder) - reach * ((elbow - shoulder).dot(reach) / reach.length_squared)
                if pole.length < .03:
                    pole = poles['R']
                limbs.arm(p, 'R', target, pole, chest @ rot.slerp(relaxed[2], w).to_matrix())
                continue
            else:
                shoulder, elbow = p.heads['UpperArm.R'], p.heads['Forearm.R']
                reach = target - shoulder
                pole = (elbow - shoulder) - reach * ((elbow - shoulder).dot(reach) / reach.length_squared)
            saved_hand = p.rots['Hand.' + side].to_quaternion()
            hand_rot = saved_hand.slerp(turn[side] @ saved_hand, w).to_matrix()
            limbs.arm(p, side, target, pole, hand_rot)
        # Bow, nocked arrow and string follow the hands that carry them.
        carry(p, {**source, 'Hand.L': before['Hand.L']}, ['BowTop', 'BowBottom', 'BowString'], 'Hand.L')
        if 10 <= frame <= 21:
            carry(p, source, ['Arrow'], 'BowString')
        elif 5 <= frame < 10:
            carry(p, {**source, 'Hand.R': before['Hand.R']}, ['Arrow'], 'Hand.R')
        return p
    return pose


# -- Run --------------------------------------------------------------------
def foot_track(t):
    """Ankle placement (forward, height) and toe pitch for one foot at cycle time t."""
    if t < STANCE:
        u = t / STANCE
        forward = FOOT_FRONT - (FOOT_FRONT + FOOT_BACK) * u
        pitch = interpolate([(0, -.18), (.35, 0), (.7, .05), (1, .55)], u)[0]
        height = ANKLE + .20 * math.sin(max(0, pitch))
        return forward, height, pitch
    s = (t - STANCE) / (1 - STANCE)
    # Heel kicks up behind, then the knee drives the foot forward to land.
    forward = -FOOT_BACK + (FOOT_FRONT + FOOT_BACK) * smooth(s) ** 1.15
    forward -= .14 * math.sin(math.pi * min(1, s / .55))
    height = ANKLE + .20 * math.sin(.55) * (1 - smooth(s / .2)) + LIFT * math.sin(math.pi * s ** .8)
    pitch = interpolate([(0, .55), (.25, .75), (.6, .1), (1, -.18)], s)[0]
    return forward, height, pitch


def run_pose(rig, limbs, relaxed, t):
    p = Pose(rig, relaxed)
    cycle = t * math.tau
    swing = math.cos(cycle)                   # +1: left foot forward, right arm forward
    bob = -.10 - .055 * math.cos(2 * math.tau * (t - STANCE / 2))
    yaw = RUN_YAW + .07 * swing
    p.place('Pelvis', rig.data.bones['Pelvis'].head_local + V((0, 0, bob)), rotation(x=.13, z=yaw))
    p.child('Spine', rotation(x=.21, z=RUN_YAW + .02 * swing))
    p.child('Chest', rotation(x=.26, z=RUN_YAW - .06 * swing))
    # The hood is sculpted already looking downrange (-X): the head needs no body yaw.
    p.child('Neck', rotation(x=.06, z=RUN_YAW * .5))
    p.child('Head', rotation(y=-.04 + .02 * math.cos(2 * cycle), z=HEAD_TURN))
    hip_yaw = rotation(z=yaw)
    for side, offset in [('L', 0), ('R', .5)]:
        forward, height, pitch = foot_track((t + offset) % 1)
        ankle = hip_yaw @ V((-.17 if side == 'L' else .17, -forward, 0)) + V((0, 0, height))
        reached, _ = limbs.leg(p, side, ankle, hip_yaw @ V((0, -1, .15)), hip_yaw @ rotation(x=pitch))
        if (t + offset) % 1 < STANCE:
            assert (reached - ankle).length < 1e-3, ('stance leg cannot reach the ground', side, t)
    chest = p.rots['Chest']
    for side, amount in [('R', swing), ('L', -swing)]:
        shoulder = body_point(p, 'Chest', limbs.bones['UpperArm.' + side].head_local - limbs.bones['Chest'].head_local)
        k = (1 + amount) / 2
        if side == 'R':
            # String hand pumps close to the body, elbow bent and pointing back.
            wrist = V((.13, .36, -.64)).lerp(V((.06, -.50, -.34)), smooth(k))
            pole = V((.25, .75, -.60)).lerp(V((.20, .55, -.80)), k)
            hand = lambda forearm: forearm @ rotation(x=.15)
        else:
            # Bow carried low and in front, upper limb tipped downrange.
            wrist = V((-.20, -.30, -.52)).lerp(V((-.22, -.46, -.46)), smooth(k))
            pole = V((-.45, .70, -.55))
            hand = bow_hand(chest @ V((0, -.42 - .05 * amount, 1)))
        limbs.arm(p, side, shoulder + chest @ wrist, chest @ pole, hand)
    carry(p, relaxed, ['BowTop', 'BowBottom', 'BowString'], 'Hand.L')
    lift = .32 + .05 * math.sin(2 * cycle - .8)
    p.child('CapeTop', rotation(x=lift, y=.04 * math.sin(cycle), z=RUN_YAW))
    p.child('CapeHem', rotation(x=lift + .26 + .09 * math.sin(2 * cycle - 1.6),
                                y=.05 * math.sin(cycle - .7), z=RUN_YAW + .05 * math.sin(cycle - .9)))
    return p


def validate(scene, rig, actions, saved_attack):
    """Loop seams, finite poses, and the saved shot's legs left untouched."""
    report = []
    legs = [n + s for n in ('Pelvis', 'Thigh.', 'Shin.', 'Foot.') for s in ('', 'L', 'R') if n + s in rig.pose.bones]
    for action in actions:
        frames = sample(scene, rig, action)
        seam = max(abs(a[i][j] - frames[-1][n][i][j]) for n, a in frames[0].items() for i in range(4) for j in range(4))
        assert seam < 2e-4, (action.name, 'loop seam', seam)
        assert all(math.isfinite(v) for f in frames for m in f.values() for row in m for v in row)
        drift = None
        if action.name == 'Heroi_Attack':
            drift = max((f[n].translation - s[n].translation).length for f, s in zip(frames, saved_attack) for n in legs)
            assert drift < 1e-3, ('attack legs changed', drift)
        report.append({'action': action.name, 'frames': len(frames), 'seam': seam, 'leg_drift': drift})
    return report


def stride_ratio():
    forward = rotation(z=RUN_YAW) @ V((0, -1, 0))
    per_cycle = (FOOT_FRONT + FOOT_BACK) / STANCE
    return per_cycle * abs(forward.dot(SCREEN_RIGHT)) / BODY_HEIGHT


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--output', type=Path)
    args = parser.parse_args(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else [])
    source = Path(bpy.data.filepath)
    scene = bpy.data.scenes['Heroi Arqueiro - Vigia Sombrio']
    bpy.context.window.scene = scene
    root, rig = scene.objects['Heroi Arqueiro'], scene.objects['Heroi - Rig']
    assert root.get('traje') == 'Vigia da Mata'
    assert not root.get('locomotion_revision'), 'Already reworked; edit the saved actions directly.'
    tracks = []
    for track in list(rig.animation_data.nla_tracks):
        tracks.append((track.name, track.mute, [(s.name, s.action.name, s.frame_start, s.repeat, s.extrapolation)
                                                for s in track.strips]))
        rig.animation_data.nla_tracks.remove(track)
    activate(rig, None)
    names = ['Heroi_Idle', 'Heroi_Run', 'Heroi_Attack']
    old = {n: bpy.data.actions[n] for n in names}
    saved = {n: sample(scene, rig, a) for n, a in old.items()}
    keep = {n: ({k: a[k] for k in a.keys()}, [(m.name, m.frame) for m in a.pose_markers]) for n, a in old.items()}
    for action in old.values():
        action.name += '_anterior'
    limbs = Limbs(rig)

    idle_pose = rebuild_idle(rig, limbs, saved['Heroi_Idle'])
    idle = bake(scene, rig, 'Heroi_Idle', len(saved['Heroi_Idle']), idle_pose, keep['Heroi_Idle'][1])
    relaxed = saved['Heroi_Idle'][0]
    run = bake(scene, rig, 'Heroi_Run', RUN_FRAMES,
               lambda f: run_pose(rig, limbs, relaxed, (f - 1) / (RUN_FRAMES - 1)),
               [('Contato esquerdo', 1), ('Contato direito', 1 + (RUN_FRAMES - 1) // 2)])
    attack = bake(scene, rig, 'Heroi_Attack', len(saved['Heroi_Attack']),
                  rebuild_attack(rig, limbs, saved['Heroi_Attack'], saved['Heroi_Idle'], idle_pose(1)),
                  keep['Heroi_Attack'][1])
    for action, name in [(idle, 'Heroi_Idle'), (attack, 'Heroi_Attack')]:
        for key, value in keep[name][0].items():
            action[key] = value
    for key, value in keep['Heroi_Run'][0].items():
        run[key] = value
    run['stride_height_ratio'] = stride_ratio()
    run['duration_seconds'] = (RUN_FRAMES - 1) / 30
    clips = validate(scene, rig, [idle, run, attack], saved['Heroi_Attack'])
    for action in old.values():
        bpy.data.actions.remove(action)
    new = {'Heroi_Idle': idle, 'Heroi_Run': run, 'Heroi_Attack': attack}
    activate(rig, None)
    for name, mute, strips in tracks:
        track = rig.animation_data.nla_tracks.new()
        track.name, track.mute = name, mute
        for strip_name, action_name, start, repeat, extrapolation in strips:
            strip = track.strips.new(strip_name, int(start), new.get(action_name) or bpy.data.actions[action_name])
            strip.repeat, strip.extrapolation = repeat, extrapolation
    rig.hide_set(True)
    root['locomotion_revision'] = REVISION
    root['animacoes'] = ('Idle, Run, Attack; corrida ereta voltada ao alvo, bracos relaxados '
                         'sem torcao; espera 1, corrida 66, disparos 141.')
    output = args.output or source
    bpy.ops.wm.save_as_mainfile(filepath=str(output))
    print('HERO_REANIMATED', json.dumps({'clips': clips, 'stride_height_ratio': run['stride_height_ratio'],
                                         'output': str(output)}), flush=True)


if __name__ == '__main__':
    main()
