"""Rebake the boar knight's Attack in the saved .blend from build_boar_knight.py's poses.

blender -b examples/unites_war/fontes/cavaleiro_javali/cavaleiro_javali.blend --python-exit-code 1 \
  --python examples/unites_war/tools/animate_boar_knight.py -- [--save | --save-copy <path>]

build_boar_knight.py builds the whole file from scratch; this script only
replaces the Attack action (and its NLA strip) with the one its pose_for now
describes, keeping the model, its materials and the other clips. The clip keeps
37 frames and Impacto on frame 19; the boar rears on its hind legs, the
forelegs are planted again before the charge and the last frame is the rest pose. Without --save nothing is written.
"""

import runpy
import sys
from pathlib import Path

import bpy

HERE = Path(__file__).resolve().parent
K = runpy.run_path(str(HERE / 'build_boar_knight.py'), run_name='boar_helpers')
MOUNT = ('Conjunto', 'Javali', 'Focinho', 'Cauda', 'Flamula', 'Orelha', 'Redea', 'Coxa', 'Canela', 'Casco')
MARKERS = [('Preparar', 10), ('Impacto', 19), ('Recuperar', 29)]
# From this frame on every hoof is planted (see pose_for's wind curve).
REARED = 18


def check(scene, rig, action):
    K['activate'](rig, action)
    first, last = map(int, action.frame_range)
    scene.frame_set(first)
    bpy.context.view_layer.update()
    start = {pb.name: pb.matrix.copy() for pb in rig.pose.bones}
    hooves = {name: m.translation.copy() for name, m in start.items() if name.startswith('Casco')}
    drift = 0
    for frame in range(first, last + 1):
        scene.frame_set(frame)
        bpy.context.view_layer.update()
        for name, rest in hooves.items():
            moved = rig.pose.bones[name].matrix.translation - rest
            assert moved.z > -.001, ('hoof below the ground', name, frame)
            # The forelegs lift while the boar rears; they are down again,
            # where they stood, before the charge.
            if name.startswith('CascoH') or frame >= REARED:
                drift = max(drift, moved.length)
    seam = max(abs(rig.pose.bones[n].matrix[i][j] - m[i][j]) for n, m in start.items() for i in range(4) for j in range(4))
    assert seam < .0002, ('seam', seam)
    assert drift < .0005, ('hooves slide', drift)
    return {'action': action.name, 'frames': [first, last], 'seam': seam, 'hoof_drift': drift}


def main():
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    scene = bpy.data.scenes['Cavaleiro goblin de javali']
    bpy.context.window.scene = scene
    rig = bpy.data.objects['Cavaleiro e javali']
    rider = [b.name for b in rig.data.bones if not b.name.startswith(MOUNT)]
    old = bpy.data.actions['Attack']
    assert int(old.frame_range[1]) == K['CLIPS']['Attack']
    assert {m.name: m.frame for m in old.pose_markers} == dict(MARKERS)
    saved = rig.animation_data.action
    old.name = 'Attack_old'
    action = K['bake'](scene, rig, 'Attack', K['CLIPS']['Attack'],
                       lambda f: K['pose_for'](rig, rider, 'Attack', f), MARKERS)
    action['loop'] = False
    old.user_remap(action)
    bpy.data.actions.remove(old)
    report = check(scene, rig, action)
    K['activate'](rig, saved)
    scene.frame_set(1)
    print('BOAR_ATTACK', report, flush=True)
    if '--save' in args:
        bpy.ops.wm.save_mainfile(compress=True)
        print('SAVED', bpy.data.filepath, flush=True)
    elif '--save-copy' in args:
        path = args[args.index('--save-copy') + 1]
        bpy.ops.wm.save_as_mainfile(filepath=path, copy=True, compress=True)
        print('SAVED_COPY', path, flush=True)


if __name__ == '__main__':
    main()
