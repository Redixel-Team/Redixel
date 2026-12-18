"""Turn the Vigia da Mata hero's Idle toward the travel direction and give it a breath.

blender -b examples/unites_war/fontes/arqueiro_heroi/vigia_da_mata.blend --python-exit-code 1 \
  --python examples/unites_war/tools/animate_hero.py -- [--save | --save-copy <path>]

The saved Idle faced the camera while Run faced downrange, so the hero stood sideways
whenever it stopped. Idle is rotated about the vertical axis to the run's heading and
breathes (chest, head, cape and bow sway). Heroi_Attack starts and ends on that idle,
turns into the archer's stance while nocking, and keeps every frame from Encaixar
flecha to Recuperar exactly as saved, so the arrow's on-screen angle does not change.
Heroi_Run is not touched. Run once on the saved clips: a second run is refused.
"""

import math
import runpy
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
H = runpy.run_path(str(HERE / 'animate_goblin_units.py'), run_name='hero_helpers')
Pose, smooth, activate = H['Pose'], H['smooth'], H['activate']
V = Vector
# The rig faces -Y and travels toward -X. Heroi_Run turns its chest about 75 degrees
# but keeps the head toward the camera; Idle turns the body a little less and the head
# back part of the way, so the face shows under the hood in three-quarter view.
YAW = -1.25
HEAD_TURN = 1.0
IDLE_FRAMES = 61
# Attack frames that stay as saved (full draw, release, follow-through).
KEEP = (10, 28)
ATTACK_END = 37
CHEST_TREE = ('Chest', 'Neck', 'Head', 'CapeTop', 'CapeHem', 'Clavicle.L', 'UpperArm.L', 'Forearm.L', 'Hand.L',
              'BowTop', 'BowBottom', 'BowString', 'Clavicle.R', 'UpperArm.R', 'Forearm.R', 'Hand.R')


def sample(scene, rig, action, frame):
    activate(rig, action)
    scene.frame_set(frame)
    bpy.context.view_layer.update()
    return {pb.name: pb.matrix.copy() for pb in rig.pose.bones}


def turn(pose, angle, names=None):
    """Rotate bones (all by default) about the vertical axis through the origin."""
    r = Matrix.Rotation(angle, 4, 'Z')
    return {n: (r @ m if names is None or n in names else m) for n, m in pose.items()}


def pivot(pose, names, center, angle, axis):
    r = Matrix.Translation(center) @ Matrix.Rotation(angle, 4, axis) @ Matrix.Translation(-center)
    return {n: (r @ m if n in names else m) for n, m in pose.items()}


def subtree(rig, name):
    return {name, *(b.name for b in rig.data.bones[name].children_recursive)}


def breathe(rig, pose, frame):
    phase = (frame - 1) / (IDLE_FRAMES - 1) * math.tau

    def wave(offset=0.0):
        # Zero at the loop's start, so Attack can begin and end on frame 1 of Idle.
        return math.sin(phase + offset) - math.sin(offset)

    breath, sway = wave(), wave(1.1)
    chest = pose['Chest'].translation.copy()
    # Body space: the rig faces -Y, so pitching about X leans the chest forward.
    pose = pivot(pose, CHEST_TREE, chest, -.045 * breath, 'X')
    pose = pivot(pose, subtree(rig, 'Head'), pose['Head'].translation.copy(), .05 * breath + .03 * sway, 'X')
    cape = subtree(rig, 'CapeTop')
    pose = pivot(pose, cape, pose['CapeTop'].translation.copy(), .05 * sway, 'X')
    pose = pivot(pose, subtree(rig, 'CapeHem'), pose['CapeHem'].translation.copy(), .08 * wave(2.0), 'X')
    bow = subtree(rig, 'Hand.L')
    pose = pivot(pose, bow, pose['Hand.L'].translation.copy(), .05 * sway, 'Y')
    return pose


def bake(scene, rig, name, end, poses, markers, extra):
    old = bpy.data.actions[name]
    old.name = name + '_old'
    action = bpy.data.actions.new(name)
    action.use_fake_user = True
    activate(rig, action)
    previous = {}
    for frame in range(1, end + 1):
        scene.frame_set(frame)
        Pose(rig, poses[frame]).keyframe(frame, previous)
    for layer in action.layers:
        for strip in layer.strips:
            for bag in strip.channelbags:
                for curve in bag.fcurves:
                    for key in curve.keyframe_points:
                        key.interpolation = 'LINEAR'
    for label, frame in markers:
        action.pose_markers.new(label).frame = frame
    for key, value in {**dict(old.items()), **extra}.items():
        action[key] = value
    old.user_remap(action)
    bpy.data.actions.remove(old)
    return action


def compare(scene, rig, action, poses, frames):
    activate(rig, action)
    worst = 0
    for frame in frames:
        scene.frame_set(frame)
        bpy.context.view_layer.update()
        for pb in rig.pose.bones:
            m = poses[frame][pb.name]
            worst = max(worst, max(abs(pb.matrix[i][j] - m[i][j]) for i in range(4) for j in range(4)))
    return worst


def main():
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    scene = bpy.data.scenes['Heroi Arqueiro - Vigia Sombrio']
    bpy.context.window.scene = scene
    rig = bpy.data.objects['Heroi - Rig']
    idle, attack = bpy.data.actions['Heroi_Idle'], bpy.data.actions['Heroi_Attack']
    assert 'facing_yaw' not in idle, 'Heroi_Idle is already turned; run this on the saved clips only.'
    saved = rig.animation_data.action

    head = subtree(rig, 'Head')

    def face(pose, weight):
        # Turn the whole pose toward travel; the head stays partly toward the viewer.
        pose = pivot(pose, head, pose['Head'].translation.copy(), HEAD_TURN * weight, 'Z')
        return turn(pose, YAW * weight)

    base = sample(scene, rig, idle, 1)
    # Breathe in body space (facing -Y), then turn the whole pose.
    idle_poses = {f: face(breathe(rig, base, f), 1) for f in range(1, IDLE_FRAMES + 1)}
    attack_poses = {}
    for f in range(1, ATTACK_END + 1):
        pose = sample(scene, rig, attack, f)
        if f < KEEP[0]:
            weight = 1 - smooth((f - 1) / (KEEP[0] - 1))
        elif f > KEEP[1]:
            weight = smooth((f - KEEP[1]) / (ATTACK_END - KEEP[1]))
        else:
            weight = 0
        attack_poses[f] = face(pose, weight)
    attack_markers = [(m.name, m.frame) for m in attack.pose_markers]
    idle_markers = [('Inspirar', 1), ('Expirar', 31)]

    new_idle = bake(scene, rig, 'Heroi_Idle', IDLE_FRAMES, idle_poses, idle_markers, {'facing_yaw': YAW})
    new_attack = bake(scene, rig, 'Heroi_Attack', ATTACK_END, attack_poses, attack_markers, {'facing_yaw': YAW})
    report = {
        'idle_seam': compare(scene, rig, new_idle, {1: idle_poses[IDLE_FRAMES]}, [1]),
        'attack_kept_frames_error': compare(scene, rig, new_attack, attack_poses, range(KEEP[0], KEEP[1] + 1)),
        'attack_starts_on_idle': compare(scene, rig, new_attack, {1: idle_poses[1], ATTACK_END: idle_poses[1]}, [1, ATTACK_END]),
    }
    assert all(v < 1e-4 for v in report.values()), report
    activate(rig, saved)
    print('HERO_ANIMATIONS', report, flush=True)
    if '--save' in args:
        bpy.ops.wm.save_mainfile()
        print('SAVED', bpy.data.filepath, flush=True)
    elif '--save-copy' in args:
        path = args[args.index('--save-copy') + 1]
        bpy.ops.wm.save_as_mainfile(filepath=path, copy=True)
        print('SAVED_COPY', path, flush=True)


if __name__ == '__main__':
    main()
