"""Write the goblin troops' Idle clips: a 2 s breathing loop, like the ogre's.

blender -b examples/unites_war/fontes/goblin_saqueador/soldado_de_campanha.blend --python-exit-code 1 \
  --python examples/unites_war/tools/animate_troop_idles.py -- [--save | --save-copy <path>]
blender -b examples/unites_war/fontes/tropas/tropas_de_campanha.blend --python-exit-code 1 \
  --python examples/unites_war/tools/animate_troop_idles.py -- [--save | --save-copy <path>]

The first file holds the saqueador ('Idle'); the second the archer
('Arqueiro_Idle') and the guard ('Guardiao_Idle'). The sprite exporters pick the
clips up by name. Each loop is 61 frames at 30 fps (frame 61 equals frame 1), the
feet stay planted, and an existing clip of the same name is replaced. The ogre has
its own script, animate_ogre.py. Without --save nothing is written; --save-copy
writes a separate .blend to preview, leaving the source untouched.

- Saqueador: a low, restless stance; the dagger held forward bobs with each breath.
- Guardião: shield half raised, sword ready; the chest heaves behind the shield.
- Arqueiro: bow at the side, weight shifting from foot to foot as it breathes.
"""

import math
import runpy
import sys
from pathlib import Path

import bpy

HERE = Path(__file__).resolve().parent
H = runpy.run_path(str(HERE / 'animate_goblin_units.py'), run_name='idle_helpers')
O = runpy.run_path(str(HERE / 'animate_ogre.py'), run_name='idle_helpers')
Pose, bake, rotation, activate = H['Pose'], H['bake'], H['rotation'], H['activate']
check = O['check']

FRAMES = 61  # 2 s at 30 fps; frame 61 equals frame 1
MARKERS = [('Inspirar', 1), ('Expirar', 31)]


def cycle(frame):
    """One slow breath per loop, and a weight shift a little behind it."""
    phase = (frame - 1) / (FRAMES - 1) * math.tau
    return math.sin(phase), math.sin(phase + .8)


# The goblins face -Y; +X is their right, Z is up. Rest hands: right
# (.81, -.245, 1.225), left (-.61, -.185, 1.15).
def raider_pose(rig, frame):
    breath, sway = cycle(frame)
    p = Pose(rig)
    p.torso(drop=.07 - .035 * breath, forward=.02, lean=.12 - .06 * breath, yaw=.05 * sway, twist=.08 * sway)
    p.legs()
    # Dagger forward and low, the tip bobbing with the breath.
    p.arm('R', (.80, -.40 + .05 * sway, 1.30 + .07 * breath), rotation(x=.60 + .14 * sway, z=-.10),
          pole=(1, .45, -.45))
    p.arm('L', (-.60, -.34 - .05 * sway, 1.22 + .06 * breath), rotation(x=-.30))
    return p


def guard_pose(rig, frame):
    breath, sway = cycle(frame)
    p = Pose(rig)
    p.torso(drop=.05 - .03 * breath, forward=.01, lean=.07 - .05 * breath, yaw=.035 * sway, twist=.06 * sway)
    p.legs()
    p.arm('R', (.84, -.32 + .04 * sway, 1.30 + .06 * breath), rotation(x=.35 + .08 * sway, z=-.05),
          pole=(1, .5, -.4))
    # Shield half raised, turned toward the enemy.
    cover = .55 + .10 * breath
    p.arm('L', (-.56, -.40 - .03 * sway, 1.34 + .06 * breath), rotation(x=-.10 * cover, z=-.14 * cover),
          pole=(-1, .2, -.5))
    return p


def archer_pose(rig, frame):
    breath, sway = cycle(frame)
    p = Pose(rig)
    p.torso(drop=.04 - .03 * breath, lean=.05 - .045 * breath, yaw=.05 * sway, twist=.08 * sway)
    p.legs()
    p.arm('R', (.82, -.28 + .05 * sway, 1.28 + .06 * breath), rotation(x=.05 * sway))
    p.arm('L', (-.62, -.24 - .05 * sway, 1.20 + .06 * breath), rotation(x=-.20))
    p.bow()
    return p


# rig, action, pose
TROOPS = [
    ('Rig Saqueador', 'Idle', raider_pose),
    ('Goblin Guardiao - Rig Saqueador', 'Guardiao_Idle', guard_pose),
    ('Goblin Arqueiro - Rig Saqueador', 'Arqueiro_Idle', archer_pose),
]


def main():
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    report = []
    for rig_name, name, fn in TROOPS:
        rig = bpy.data.objects.get(rig_name)
        if rig is None:
            continue
        scene = rig.users_scene[0]
        bpy.context.window.scene = scene
        saved = rig.animation_data.action.name if rig.animation_data and rig.animation_data.action else None
        old = bpy.data.actions.get(name)
        if old:
            old.name = name + '_old'
        action = bake(scene, rig, name, FRAMES, lambda f, fn=fn, rig=rig: fn(rig, f), MARKERS)
        action['loop'] = True
        if old:
            old.user_remap(action)
            bpy.data.actions.remove(old)
        report.append(check(scene, rig, action))
        activate(rig, bpy.data.actions.get(saved) if saved else None)
    assert report, 'No goblin troop rig in ' + bpy.data.filepath
    print('TROOP_IDLES', report, flush=True)
    if '--save' in args:
        bpy.ops.wm.save_mainfile(compress=True)
        print('SAVED', bpy.data.filepath, flush=True)
    elif '--save-copy' in args:
        path = args[args.index('--save-copy') + 1]
        bpy.ops.wm.save_as_mainfile(filepath=path, copy=True, compress=True)
        print('SAVED_COPY', path, flush=True)


if __name__ == '__main__':
    main()
