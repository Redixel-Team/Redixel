"""Write the ogre's Idle clip and a heavier two-handed Attack into the troops file.

blender -b examples/unites_war/fontes/tropas/tropas_de_campanha.blend --python-exit-code 1 \
  --python examples/unites_war/tools/animate_ogre.py -- [--save | --save-copy <path>]

Ogro_Run is kept. Ogro_Attack keeps 43 frames with Impacto on frame 23, so the game's
hit timing does not change. Ogro_Idle is a 2 s breathing loop, which the sprite
exporter picks up by name. Without --save nothing is written; --save-copy writes a
separate .blend to preview, leaving the source untouched.
"""

import math
import runpy
import sys
from pathlib import Path

import bpy
from mathutils import Vector

HERE = Path(__file__).resolve().parent
H = runpy.run_path(str(HERE / 'animate_goblin_units.py'), run_name='ogre_helpers')
Pose, bake, rotation, smooth, activate = H['Pose'], H['bake'], H['rotation'], H['smooth'], H['activate']
V = Vector
EASE = {
    'smooth': smooth,
    # Accelerate into the key: the club falls faster and faster until it lands.
    'in': lambda t: max(0, min(1, t)) ** 2.6,
    # Decelerate into the key: arriving at the top of the swing, or settling.
    'out': lambda t: 1 - (1 - max(0, min(1, t))) ** 2.2,
}


def interpolate(keys, frame):
    """keys: (frame, easing into this key, *values)."""
    for a, b in zip(keys, keys[1:]):
        if a[0] <= frame <= b[0]:
            t = EASE[b[1]]((frame - a[0]) / (b[0] - a[0]))
            return [u + (v - u) * t for u, v in zip(a[2:], b[2:])]
    return list(keys[-1][2:])


# Right hand (club) path. The ogre faces -Y; +X is its right side, Z is up.
#  frame, ease,     drop, fwd,  lean, twist,  hand x, y,    z,    club tilt (+ forward)
ATTACK = [
    (1,  'smooth', 0,    0,    0,    0,      1.76, -.19, 1.90,  0),
    (6,  'smooth', .14,  .02,  .10,  .06,    1.30, -.55, 2.25,  .35),   # Firmar os pes: both hands on the club
    (12, 'smooth', .08, -.03, -.08,  .14,    1.00, -.20, 3.55, -.45),
    (18, 'out',    .08, -.06, -.30,  .20,    .80,  .42, 4.70, -1.55),   # Erguer porrete: club behind the head
    (20, 'smooth', .10, -.07, -.33,  .21,    .78,  .48, 4.78, -1.65),   # brief hang at the top
    (23, 'in',     .38,  .22,  .80, -.06,    .75, -1.80, 1.00, 1.90),   # Impacto: club head on the ground
    (24, 'out',    .45,  .25,  .88, -.07,    .75, -1.85, .90,  2.00),   # body keeps sinking after the hit
    (26, 'smooth', .40,  .23,  .82, -.06,    .75, -1.80, .95,  1.95),   # Peso do golpe
    (31, 'smooth', .33,  .19,  .68, -.04,    .85, -1.60, 1.12, 1.80),
    (36, 'smooth', .25,  .12,  .25,  0,      1.25, -.80, 1.70, .90),    # Recuperar
    (43, 'smooth', 0,    0,    0,    0,      1.76, -.19, 1.90,  0),
]
# How much the left hand holds the club (0 = hanging at rest).
GRIP = [(1, 'smooth', 0), (7, 'smooth', 1), (30, 'smooth', 1), (40, 'smooth', 0), (43, 'smooth', 0)]
# Left grip below the right hand along the handle, in the right hand's rest frame.
GRIP_OFFSET = V((-.10, -.18, -.42))


def attack_pose(rig, frame):
    drop, forward, lean, twist, x, y, z, tilt = interpolate(ATTACK, frame)
    (grip,) = interpolate(GRIP, frame)
    # A short shake right after the hit sells the weight of the blow.
    shake = .035 * math.sin((frame - 23) * 2.4) * math.exp(-(frame - 23) / 2.2) if frame > 23 else 0
    p = Pose(rig)
    p.torso(drop + abs(shake), forward, lean + shake, yaw=0, twist=twist)
    p.legs()
    right = p.arm('R', (x, y, z), rotation(x=tilt))
    hand_rot = p.rots['Hand.R']
    rest_left = rig.data.bones['Hand.L'].head_local
    target = V(right) + hand_rot @ GRIP_OFFSET
    left = rest_left.lerp(target, grip)
    p.arm('L', left, rotation(x=tilt * grip), pole=(-1, .6, -.5))
    if frame in (1, 43):
        p = Pose(rig)
    return p


IDLE_FRAMES = 61  # 2 s at 30 fps; frame 61 equals frame 1


def idle_pose(rig, frame):
    phase = (frame - 1) / (IDLE_FRAMES - 1) * math.tau
    breath = math.sin(phase)            # one slow, heavy breath per loop
    sway = math.sin(phase + .8)
    p = Pose(rig)
    p.torso(drop=.08 - .06 * breath, forward=.01, lean=.08 - .07 * breath, yaw=.03 * sway, twist=.05 * sway)
    p.legs()
    p.arm('R', (1.74, -.22 + .05 * sway, 1.92 + .10 * breath), rotation(x=.10 * sway))
    p.arm('L', (-1.72, -.20 - .05 * sway, 1.93 + .10 * breath), rotation(x=-.07 * sway))
    return p


def check(scene, rig, action, planted=True):
    activate(rig, action)
    first, last = map(int, action.frame_range)
    scene.frame_set(first)
    bpy.context.view_layer.update()
    start = {pb.name: pb.matrix.copy() for pb in rig.pose.bones}
    scene.frame_set(last)
    bpy.context.view_layer.update()
    seam = max(abs(rig.pose.bones[n].matrix[i][j] - m[i][j]) for n, m in start.items() for i in range(4) for j in range(4))
    drift = 0
    for frame in range(first, last + 1):
        scene.frame_set(frame)
        bpy.context.view_layer.update()
        if planted:
            drift = max(drift, *((rig.pose.bones['Foot.' + s].matrix.translation - rig.data.bones['Foot.' + s].head_local).length for s in 'LR'))
    assert seam < .0002, (action.name, 'seam', seam)
    assert drift < .0003, (action.name, 'feet slide', drift)
    return {'action': action.name, 'frames': [first, last], 'seam': seam, 'foot_drift': drift}


def main():
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    scene = bpy.data.scenes['Unites War - Tropas animadas']
    bpy.context.window.scene = scene
    rig = bpy.data.objects['Ogro - Rig']
    saved = rig.animation_data.action
    report = []
    for name, end, fn, markers in [
        ('Ogro_Idle', IDLE_FRAMES, idle_pose, [('Inspirar', 1), ('Expirar', 31)]),
        ('Ogro_Attack', 43, attack_pose, [('Firmar os pes', 6), ('Erguer porrete', 18), ('Impacto', 23),
                                          ('Peso do golpe', 26), ('Recuperar', 36)]),
    ]:
        old = bpy.data.actions.get(name)
        if old:
            old.name = name + '_old'
        action = bake(scene, rig, name, end, lambda f, fn=fn: fn(rig, f), markers)
        action['loop'] = name.endswith(('Run', 'Idle'))
        if old:
            old.user_remap(action)
            bpy.data.actions.remove(old)
        report.append(check(scene, rig, action))
    activate(rig, saved)
    print('OGRE_ANIMATIONS', report, flush=True)
    if '--save' in args:
        bpy.ops.wm.save_mainfile()
        print('SAVED', bpy.data.filepath, flush=True)
    elif '--save-copy' in args:
        path = args[args.index('--save-copy') + 1]
        bpy.ops.wm.save_as_mainfile(filepath=path, copy=True)
        print('SAVED_COPY', path, flush=True)


if __name__ == '__main__':
    main()
