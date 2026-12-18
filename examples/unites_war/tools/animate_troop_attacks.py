"""Rewrite the goblin troops' Attack clips with a wind-up, a committed blow and a recovery.

blender -b examples/unites_war/fontes/goblin_saqueador/soldado_de_campanha.blend --python-exit-code 1 \
  --python examples/unites_war/tools/animate_troop_attacks.py -- [--save | --save-copy <path>]
blender -b examples/unites_war/fontes/tropas/tropas_de_campanha.blend --python-exit-code 1 \
  --python examples/unites_war/tools/animate_troop_attacks.py -- [--save | --save-copy <path>]

The first file holds the saqueador ('Attack'); the second the archer
('Arqueiro_Attack') and the guard ('Guardiao_Attack'). Each clip keeps its length
and its hit marker (Corte, Disparo or Impacto) on the same frame, so the game's
timing does not change; the feet stay planted and the last frame is the rest pose.
The ogre has its own script, animate_ogre.py. Without --save nothing is written.

- Saqueador: coils back with the dagger high behind the head, then lunges into a
  diagonal slash, the free arm thrown back for balance.
- Guardião: raises the sword over the head behind the shield, chops down with the
  whole body, then covers again with the shield.
- Arqueiro: sinks into the draw, and on release the bow hand kicks and the
  string hand flies back past the ear.
"""

import math
import runpy
import sys
from pathlib import Path

import bpy
from mathutils import Vector

HERE = Path(__file__).resolve().parent
H = runpy.run_path(str(HERE / 'animate_goblin_units.py'), run_name='attack_helpers')
O = runpy.run_path(str(HERE / 'animate_ogre.py'), run_name='attack_helpers')
Pose, bake, rotation, smooth, activate = H['Pose'], H['bake'], H['rotation'], H['smooth'], H['activate']
interpolate, check = O['interpolate'], O['check']
V = Vector


def shake(frame, hit, size, decay=1.8):
    """A short tremor after the blow lands, which sells its weight."""
    return size * math.sin((frame - hit) * 2.6) * math.exp(-(frame - hit) / decay) if frame > hit else 0


# --- Saqueador: 10 frames, Corte on 5 ------------------------------------------
# The goblins face -Y; +X is their right, Z is up. The dagger is in the right
# hand and points up at rest; blade tilt turns it forward (+) or back (-).
#  frame ease     drop  fwd   lean  yaw   twist  dagger x, y,    z,    tilt   free hand x, y,  z
RAIDER = [
    (1,  'smooth', 0,    0,    0,    0,    0,     .81, -.245, 1.225, 0,     -.61, -.185, 1.15),
    (3,  'out',    .10, -.04, -.14,  .06,  .14,   .66,  .20, 2.56, -.45,   -.50, -.55, 1.55),  # Preparar
    (4,  'smooth', .11, -.04, -.15,  .06,  .15,   .64,  .24, 2.60, -.55,   -.50, -.57, 1.57),
    (5,  'in',     .16,  .16,  .42, -.16, -.40,   .30, -1.00, 1.42, 1.75,  -.66,  .22, 1.32),  # Corte
    (6,  'out',    .18,  .18,  .48, -.18, -.44,   .22, -1.02, 1.22, 2.15,  -.68,  .26, 1.28),
    (8,  'smooth', .07,  .06,  .16, -.06, -.14,   .64, -.50, 1.28,  .70,   -.64, -.05, 1.22),  # Recuperar
    (10, 'smooth', 0,    0,    0,    0,    0,     .81, -.245, 1.225, 0,     -.61, -.185, 1.15),
]


def raider_pose(rig, frame):
    drop, forward, lean, yaw, twist, x, y, z, tilt, lx, ly, lz = interpolate(RAIDER, frame)
    s = shake(frame, 5, .03, 1.2)
    p = Pose(rig)
    p.torso(drop + abs(s), forward, lean + s, yaw=yaw, twist=twist)
    p.legs()
    p.arm('R', (x, y, z), rotation(x=tilt, z=-.15 * max(0, tilt)), pole=(1, .45, -.45))
    p.arm('L', (lx, ly, lz), rotation(x=-.6 * min(1, abs(ly - -.185) / .4)))
    if frame in (1, 10):
        p = Pose(rig)
    return p


# --- Guardião: 25 frames, Impacto on 12 ----------------------------------------
# The shield is on the left forearm; `cover` turns it to face the enemy.
#  frame ease     drop  fwd   lean  yaw   twist  sword x, y,   z,    tilt   shield x, y,   z,  cover
GUARD = [
    (1,  'smooth', 0,    0,    0,    0,    0,    .81, -.245, 1.225, 0,     -.61, -.185, 1.15, 0),
    (4,  'smooth', .05,  0,    .04,  .04,  .10,  .86, -.10, 1.55,  .15,   -.52, -.50, 1.48, .8),
    (7,  'out',    .08, -.05, -.14,  .06,  .16,  .62,  .18, 2.62, -.60,   -.50, -.58, 1.58, 1),   # Preparar espada
    (9,  'smooth', .09, -.06, -.16,  .06,  .17,  .60,  .22, 2.66, -.70,   -.50, -.58, 1.60, 1),
    (12, 'in',     .17,  .15,  .46, -.12, -.36,  .34, -.92, 1.30, 2.00,   -.62, -.30, 1.40, .4),  # Impacto
    (13, 'out',    .19,  .16,  .50, -.13, -.38,  .30, -.92, 1.16, 2.20,   -.63, -.28, 1.38, .4),
    (16, 'smooth', .10,  .06,  .18, -.04, -.10,  .78, -.30, 1.30,  .80,   -.48, -.62, 1.58, 1),   # Cobrir com escudo
    (22, 'smooth', .03,  .01,  .04,  0,    0,    .80, -.25, 1.25,  .10,   -.58, -.30, 1.25, .3),  # Recuperar
    (25, 'smooth', 0,    0,    0,    0,    0,    .81, -.245, 1.225, 0,     -.61, -.185, 1.15, 0),
]


def guard_pose(rig, frame):
    drop, forward, lean, yaw, twist, x, y, z, tilt, lx, ly, lz, cover = interpolate(GUARD, frame)
    s = shake(frame, 12, .035)
    p = Pose(rig)
    p.torso(drop + abs(s), forward, lean + s, yaw=yaw, twist=twist)
    p.legs()
    p.arm('R', (x, y, z), rotation(x=tilt, z=-.12 * max(0, tilt)), pole=(1, .5, -.4))
    p.arm('L', (lx, ly, lz), rotation(x=-.10 * cover, z=-.14 * cover), pole=(-1, .2, -.5))
    if frame in (1, 25):
        p = Pose(rig)
    return p


# --- Arqueiro: 37 frames, Disparo on 18 ----------------------------------------
# The bow is in the right hand and the left hand draws. Aim and draw follow the
# saved clip (animate_goblin_units.py); the bow hand and the nock are where they
# were at release, so the arrow still leaves from the same point.
ARCHER_KEYS = [(1, 0, 0), (5, .22, 0), (10, 1, 0), (17, 1, 1), (18, 1, .15), (20, 1, 0), (25, .70, 0), (37, 0, 0)]


def archer_interpolate(frame):
    for a, b in zip(ARCHER_KEYS, ARCHER_KEYS[1:]):
        if a[0] <= frame <= b[0]:
            t = smooth((frame - a[0]) / (b[0] - a[0]))
            return [u + (v - u) * t for u, v in zip(a[1:], b[1:])]
    return list(ARCHER_KEYS[-1][1:])


def recoil(frame):
    """0 until the release, a quick kick that settles by frame 26."""
    if frame <= 18:
        return 0
    t = (frame - 18) / 8
    return math.sin(math.pi * min(1, t)) * math.exp(-1.5 * t) * 1.6 if t < 1 else 0


def archer_pose(rig, frame):
    aim, draw = archer_interpolate(frame)
    # Holding the full draw: the body sinks a little and leans back into it.
    tense = interpolate([(1, 'smooth', 0), (10, 'smooth', .3), (17, 'smooth', 1), (18, 'smooth', 1),
                         (24, 'smooth', .2), (37, 'smooth', 0)], frame)[0]
    kick = recoil(frame)
    p = Pose(rig)
    p.torso(drop=.025 * aim + .05 * tense, lean=.04 * aim - .07 * tense - .07 * kick,
            yaw=-.15 * aim, twist=-.35 * aim - .10 * tense + .08 * kick)
    p.legs()
    hand = V((.81, -.245, 1.225)).lerp(V((.20, -.86, 1.98)), aim) + V((0, -.05, .08)) * kick
    p.arm('R', hand, rotation(z=-math.pi / 2 * aim, x=-.10 * kick))
    # Where the nock sits at full draw: after the release the string snaps
    # forward, but the hand that held it springs back from that point.
    p.bow(1)
    drawn = p.heads['BowString'].copy()
    p.bow(draw)
    nock = p.heads['BowString'].copy()
    if frame <= 5:
        left = rig.data.bones['Hand.L'].head_local.lerp(V((.18, .31, 2.25)), smooth((frame - 1) / 4))
    elif frame < 10:
        left = V((.18, .31, 2.25)).lerp(nock + V((-.02, .035, .07)), smooth((frame - 5) / 5))
    else:
        follow = V((-.02, .035, .07))
        if frame >= 18:
            # The string hand springs open and back past the ear, then returns.
            back = interpolate([(18, 'smooth', 0), (20, 'out', 1), (24, 'smooth', .6), (30, 'smooth', 0)], frame)[0]
            target = drawn + follow + V((-.08, .50, .04)) * back
        else:
            target = nock + follow
        left = rig.data.bones['Hand.L'].head_local.lerp(target, aim)
    p.arm('L', left, rotation(x=-.85 * aim, z=.1 * aim))
    if 8 <= frame <= 17:
        p.bow(draw, (nock, rotation(z=math.pi / 2 * (1 - aim)), min(1, (frame - 7) / 2)))
    elif 18 <= frame <= 23:
        # A separate root bone carries the cosmetic arrow after release.
        position = V((.105, -.25 - (frame - 17) * .38, 1.995))
        p.bow(draw, (position, H['IDENTITY'], 1 if frame < 23 else .001))
    else:
        p.bow(draw)
    if frame in (1, 37):
        p = Pose(rig)
        p.bow()
    return p


# rig, action, length, pose, markers
TROOPS = [
    ('Rig Saqueador', 'Attack', 10, raider_pose,
     [('Preparar', 3), ('Corte', 5), ('Recuperar', 8)]),
    ('Goblin Guardiao - Rig Saqueador', 'Guardiao_Attack', 25, guard_pose,
     [('Preparar espada', 7), ('Impacto', 12), ('Cobrir com escudo', 16), ('Recuperar', 22)]),
    ('Goblin Arqueiro - Rig Saqueador', 'Arqueiro_Attack', 37, archer_pose,
     [('Buscar flecha', 5), ('Mirar', 10), ('Corda tensionada', 17), ('Disparo', 18), ('Recuperar', 25)]),
]


def main():
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    report = []
    for rig_name, name, end, fn, markers in TROOPS:
        rig = bpy.data.objects.get(rig_name)
        if rig is None:
            continue
        scene = rig.users_scene[0]
        bpy.context.window.scene = scene
        saved = rig.animation_data.action.name if rig.animation_data and rig.animation_data.action else None
        old = bpy.data.actions[name]
        assert int(old.frame_range[1]) == end, (name, old.frame_range[:])
        assert {m.name: m.frame for m in old.pose_markers} == dict(markers), name
        loop = old.get('loop', False)
        old.name = name + '_old'
        action = bake(scene, rig, name, end, lambda f, fn=fn, rig=rig: fn(rig, f), markers)
        action['loop'] = loop
        old.user_remap(action)
        bpy.data.actions.remove(old)
        report.append(check(scene, rig, action))
        activate(rig, bpy.data.actions.get(saved) if saved else None)
    assert report, 'No goblin troop rig in ' + bpy.data.filepath
    print('TROOP_ATTACKS', report, flush=True)
    if '--save' in args:
        bpy.ops.wm.save_mainfile(compress=True)
        print('SAVED', bpy.data.filepath, flush=True)
    elif '--save-copy' in args:
        path = args[args.index('--save-copy') + 1]
        bpy.ops.wm.save_as_mainfile(filepath=path, copy=True, compress=True)
        print('SAVED_COPY', path, flush=True)


if __name__ == '__main__':
    main()
