"""Write the dragon troop's Idle, Run, Attack and Death clips into its model file.

blender -b examples/unites_war/fontes/dragao/dragao.blend --python-exit-code 1 \
  --python examples/unites_war/tools/animate_dragon.py -- [--save | --save-copy <path>]

The clips are named Dragao_Idle, Dragao_Run, Dragao_Attack and Dragao_Death, the
names export_character_sprites.py --group dragon reads. Attack and Death carry an
Impacto marker: the jaws snap shut on the bite, and the body hits the ground.
The dragon stands hunched forward (STANCE), and its only attack is the bite. The rig is put under
an empty, 'Dragão', the root the exporter looks for; the scene gets the export
world. Without --save nothing is written; --save-copy writes a separate .blend to
preview, leaving the source untouched. Rebuilding the model with build_dragon.py
drops these clips: run this again after it.
"""

import math
import runpy
import sys
from pathlib import Path

import bpy
from mathutils import Vector

HERE = Path(__file__).resolve().parent
H = runpy.run_path(str(HERE / 'animate_goblin_units.py'), run_name='dragon_helpers')
O = runpy.run_path(str(HERE / 'animate_ogre.py'), run_name='dragon_ogre_helpers')
Pose, bake, rotation, activate = H['Pose'], H['bake'], H['rotation'], H['activate']
interpolate, check = O['interpolate'], O['check']
V = Vector
TAIL = [f'Tail.{i}' for i in range(7)]
# Rest wrists (the Hand heads); the dragon faces -Y, +X is its right, Z is up.
REST_R, REST_L = V((.80, -.12, 1.68)), V((-.80, -.12, 1.68))


# The dragon stands hunched like a hunter: the hips tip forward, the chest
# leans over its feet, the neck reaches out and the head looks ahead.
STANCE = dict(drop=.16, forward=-.10, pitch=.55, lean=.40, neck=-.08, head=-.68)


def body(p, drop=0, forward=0, pitch=0, lean=0, yaw=0, twist=0, neck=0, head=0, stance=1.0):
    """The pelvis can tip forward, unlike Pose.torso; offsets add to the hunched stance."""
    drop, pitch, lean = drop + STANCE['drop'] * stance, pitch + STANCE['pitch'] * stance, lean + STANCE['lean'] * stance
    forward += STANCE['forward'] * stance
    neck, head = neck + STANCE['neck'] * stance, head + STANCE['head'] * stance
    rig = p.rig
    p.place('Root', rig.data.bones['Root'].head_local, rotation())
    p.place('Pelvis', rig.data.bones['Pelvis'].head_local + V((0, -forward, -drop)), rotation(x=pitch, z=yaw))
    p.child('Spine', rotation(x=pitch + lean * .45, z=yaw + twist * .4))
    p.child('Chest', rotation(x=pitch + lean, z=yaw + twist))
    p.child('Neck', rotation(x=pitch + lean * .65 + neck, z=(yaw + twist) * .4))
    p.child('Head', rotation(x=pitch + lean * .4 + neck + head, z=(yaw + twist) * .2))
    p.chest_pitch = pitch + lean


# Where the hands rest, from the shoulder: tucked under the leaning chest,
# not reaching out in front of it. Well inside the arm's reach (about 1.05),
# so the elbow stays bent and a swing shows.
HOLD = V((.06, -.22, -.58))
# The elbows point back and down, close to the flanks, instead of splaying out.
ELBOW = (.45, .85, -.30)


def hands(p, right=(0, 0, 0), left=(0, 0, 0), curl_r=0, curl_l=0, pole=ELBOW):
    """Arms tucked against the leaning chest, elbows bent back, claws ready.

    Offsets are from HOLD, in the scene's axes: x outward from the body on
    each side, -y forward, z up. The pole is given for the right arm.
    """
    for side, offset, curl, s in (('R', right, curl_r, 1), ('L', left, curl_l, -1)):
        clavicle = 'Clavicle.' + side
        p.child(clavicle)
        shoulder = p.heads[clavicle] + p.rots[clavicle] @ (
            p.bones['UpperArm.' + side].head_local - p.bones[clavicle].head_local)
        target = shoulder + V((s * (HOLD.x + offset[0]), HOLD.y + offset[1], HOLD.z + offset[2]))
        p.arm(side, target, rotation(x=.70 + curl), pole=(pole[0] * s, *pole[1:]))


def extras(p, jaw=0, wings=0, tail_sway=0, tail_lift=0, tail_wave=0, keep_up=.75, wing_dip=0):
    """Jaw, wings and tail, which Pose leaves at rest unless placed. wing_dip
    tips both wings down (positive) or up about the shoulder, as weight would."""
    p.child('Jaw', p.rots['Head'] @ rotation(x=jaw))
    # Wings stay upright over the back while the chest leans forward (keep_up
    # of the lean; a falling body takes them down with it) or back: tipped with
    # it they would lie flat and edge-on to the camera.
    chest = getattr(p, 'chest_pitch', 0)
    upright = rotation(x=-chest * (keep_up if chest > 0 else .9 * min(1, wings * 1.5)))
    for side, s in (('L', -1), ('R', 1)):
        # Spread swings the folded wing out to the side and up.
        arm = upright @ p.rots['Chest'] @ rotation(x=-.12 * wings + wing_dip, y=s * .62 * wings)
        p.child('WingArm.' + side, arm)
        # The tip lags the arm, so a dip bends the wing a little more at its end.
        p.child('WingTip.' + side, arm @ rotation(x=wing_dip * .6, y=s * .45 * wings))
    # The tail balances the leaning body: it starts level behind the hips.
    rot = p.rots['Pelvis'] @ rotation(x=-.40)
    for i, name in enumerate(TAIL):
        # The tip moves most, a beat behind the base.
        bend = .35 + .65 * i / 6
        rot = rot @ rotation(x=tail_lift * bend * .45, z=(tail_sway + tail_wave * math.sin(i * .9)) * bend * .40)
        p.child(name, rot)


# --- Idle: a slow, heavy breath; the tail and wings drift with it. -------------
IDLE_FRAMES = 61  # 2 s at 30 fps; frame 61 equals frame 1


def idle(rig, frame):
    phase = (frame - 1) / (IDLE_FRAMES - 1) * math.tau
    breath, sway = math.sin(phase), math.sin(phase + .8)
    p = Pose(rig)
    body(p, drop=.03 - .03 * breath, lean=-.04 * breath, yaw=.03 * sway, twist=.05 * sway,
         neck=-.05 * breath, head=.05 * breath + .04 * sway)
    p.legs()
    # The claws flex in turn as it breathes.
    hands(p, right=(.02 * breath, -.09 * sway, .07 * breath), left=(.02 * breath, .09 * sway, .07 * breath),
          curl_r=.18 * sway, curl_l=-.18 * sway)
    extras(p, jaw=.06 + .06 * max(0, breath), wings=.10 + .06 * breath, tail_sway=.18 * sway,
           tail_lift=.05 * breath, tail_wave=.10 * math.sin(phase * 2))
    return p


# --- Run: heavy, stomping strides, head low; arms and tail swing. -------------
RUN_FRAMES = 33  # 32-frame stride; frame 33 equals frame 1


def run(rig, frame):
    phase = (frame - 1) / (RUN_FRAMES - 1) * math.tau
    p = Pose(rig)
    body(p, drop=.06 + .05 * math.cos(2 * phase), forward=.06, lean=.10 + .03 * math.cos(2 * phase),
         yaw=.05 * math.sin(phase), twist=-.09 * math.sin(phase), neck=.04, head=-.06 - .05 * math.cos(2 * phase))
    feet = {}
    for side, offset in (('R', 0), ('L', math.pi)):
        t = phase + offset
        feet[side] = rig.data.bones['Foot.' + side].head_local + V((0, -.40 * math.cos(t), .30 * max(0, -math.sin(t))))
    p.legs(feet)
    swing = math.cos(phase)
    # A foot lands at phase 0 and pi, where the body sits lowest. A beat
    # later the weight reaches the arms and wings: they sag, then spring back
    # (the second harmonic gives the rebound its snap). 1 is the deepest sag.
    weight = (math.cos(2 * phase - .8) + .3 * math.cos(4 * phase - 1.6)) / 1.3

    # Each arm swings against its leg: forward it bends and lifts the claws,
    # back it opens and hangs by the thigh. +k is back, -k forward. On each
    # footfall both hands drop with the weight and the claws flex.
    def reach(k):
        return .03 * max(0, k), .36 * k + .05 * weight, .20 * max(0, -k) - .06 * max(0, k) - .16 * weight

    hands(p, right=reach(swing), left=reach(-swing),
          curl_r=-.50 * swing + .40 * weight, curl_l=.50 * swing + .40 * weight)
    # The folded wings dip a little with each step, close a touch, and lift
    # again as it rebounds.
    extras(p, jaw=.16 + .05 * weight, wings=.15 - .07 * weight, wing_dip=.13 * weight,
           tail_sway=-.18 * math.sin(phase),
           tail_lift=.10 + .05 * math.cos(2 * phase), tail_wave=.12 * math.sin(phase + 1.2))
    return p


# --- Attack: coil the neck back, then lunge and bite; the jaws snap shut and -----
# tear with a shake of the head.
ATTACK_FRAMES, ATTACK_HIT = 43, 20
#  frame, ease,     drop, fwd,  lean,  twist, neck,  head,  jaw,  wings, tail
# The arms make way for the bite: they open a little as the neck coils, then
# fold back and up against the chest, claws clenched, so the jaws lead the
# lunge alone; they come back down as it tears loose.
#  frame, ease,     out,  fwd,   up,   curl
ARMS = [
    (1,  'smooth', 0,    0,     0,    0),
    (11, 'out',    .10,  .02,   .18, -.35),
    (14, 'smooth', .12,  .02,   .22, -.40),
    (18, 'in',     .08,  .20,   .26,  .95),
    (21, 'out',    .08,  .22,   .28, 1.05),
    (28, 'smooth', .08,  .18,   .24,  .95),
    (34, 'smooth', .04,  .06,   .08,  .40),
    (43, 'smooth', 0,    0,     0,    0),
]
ATTACK = [
    (1,  'smooth', 0,    0,    0,     0,     0,     0,     .06,  .10,  0),
    (10, 'out',    .00, -.16, -.30,   .06,  -.50,   .30,   .60,  .55,  .25),  # Recuar o pescoço
    (14, 'smooth', .01, -.18, -.34,   .08,  -.56,   .36,   .80,  .65,  .30),
    (18, 'in',     .20,  .54,  .36,  -.04,   .64,  -.28,  1.00,  .35,  .10),  # Bote
    (20, 'out',    .22,  .62,  .42,  -.06,   .72,  -.22,   0,    .30,  .05),  # Impacto: a mordida fecha
    (24, 'smooth', .21,  .57,  .38,   .10,   .65,  -.16,   0,    .28,  .08),
    (28, 'smooth', .20,  .52,  .35,  -.10,   .58,  -.14,   0,    .25,  .10),  # Rasgar
    (34, 'smooth', .09,  .20,  .14,   0,     .20,  -.06,   .10,  .18,  .05),  # Recuperar
    (43, 'smooth', 0,    0,    0,     0,     0,     0,     .06,  .10,  0),
]


def attack(rig, frame):
    drop, forward, lean, twist, neck, head, jaw, wings, tail = interpolate(ATTACK, frame)
    # The head shakes as the teeth sink in, tearing at the foe.
    after = frame - ATTACK_HIT
    shake = .07 * math.sin(after * 1.6) * math.exp(-after / 5) if after > 0 else 0
    p = Pose(rig)
    body(p, drop, forward, lean=lean, twist=twist + shake, neck=neck, head=head)
    p.legs()
    out, fwd, up, curl = interpolate(ARMS, frame)
    # The left arm a beat behind the right, and a little shorter in its reach.
    l_out, l_fwd, l_up, l_curl = interpolate(ARMS, max(1, frame - 1.5))
    hands(p, right=(out, fwd, up), left=(l_out, l_fwd * .85, l_up * .9), curl_r=curl, curl_l=l_curl)
    extras(p, jaw=jaw, wings=wings, tail_lift=tail, tail_sway=.6 * twist - 2 * shake,
           tail_wave=.10 * math.sin(frame * .35) * wings)
    if frame in (1, ATTACK_FRAMES):
        p = Pose(rig)
        body(p)
        p.legs()
        hands(p)
        extras(p, jaw=.06, wings=.10)
    return p


# --- Death: a roar of pain, the knees give, and it falls on its face. ---------
DEATH_FRAMES, DEATH_HIT = 60, 42
#  frame, ease,     drop, fwd,  pitch, lean, neck,  head, stance, right hand x, y, z,  left hand x, y, z,  wings, jaw, tail
DEATH = [
    (1,  'smooth', 0,    0,    0,     0,    0,     0,    1,   None, None, None,    None, None, None,    .10,  .06, 0),
    (8,  'out',    .05, -.12,  0,    -.34, -.25,  -.40,  .3,   .92, -.25, 2.60,    -.90, -.20, 2.48,    1.0,  .75, .35),
    (14, 'smooth', .18, -.10,  .05,  -.20, -.18,  -.30,  .2,   .90, -.40, 2.20,    -.88, -.36, 2.10,    .85,  .65, .25),
    (24, 'smooth', .55, -.02,  .20,   .20,  .00,   .05,  0,    .70, -.70, 1.30,    -.70, -.66, 1.25,    .55,  .40, .05),
    (32, 'smooth', .78,  .18,  .45,   .55,  .10,   .15,  0,    .62, -1.05, .55,    -.62, -1.00, .50,    .35,  .45, -.10),
    (42, 'in',     .85,  .42,  .95,   .95,  .25,   .25,  0,    .66, -1.40, .10,    -.66, -1.36, .10,    .15,  .55, -.25),  # Impacto
    (46, 'out',    .82,  .40,  .88,   .85,  .18,   .18,  0,    .66, -1.40, .14,    -.66, -1.36, .14,    .20,  .50, -.18),
    (52, 'smooth', .85,  .42,  .95,   .96,  .26,   .28,  0,    .66, -1.40, .10,    -.66, -1.36, .10,    .14,  .48, -.25),
    (60, 'smooth', .85,  .42,  .95,   .97,  .28,   .30,  0,    .66, -1.40, .10,    -.66, -1.36, .10,    .12,  .45, -.26),
]


def stance_hands(rig):
    """Where the tucked hands rest in the stance, to start the fall from there."""
    p = Pose(rig)
    body(p)
    p.legs()
    hands(p)
    return p.heads['Hand.R'].copy(), p.heads['Hand.L'].copy()


def death(rig, frame):
    if DEATH[0][9] is None:
        right, left = stance_hands(rig)
        DEATH[0] = DEATH[0][:9] + (*right, *left) + DEATH[0][15:]
    drop, forward, pitch, lean, neck, head, stance, rx, ry, rz, lx, ly, lz, wings, jaw, tail = interpolate(DEATH, frame)
    p = Pose(rig)
    body(p, drop, forward, pitch=pitch, lean=lean, neck=neck, head=head, stance=stance)
    p.legs()
    p.arm('R', V((rx, ry, rz)), rotation(x=.5 * pitch), pole=(1, .3, .3))
    p.arm('L', V((lx, ly, lz)), rotation(x=.5 * pitch), pole=(-1, .3, .3))
    extras(p, jaw=jaw, wings=wings, tail_lift=tail, tail_sway=.15 * pitch, keep_up=.75 * stance)
    return p


CLIPS = [
    ('Dragao_Idle', IDLE_FRAMES, idle, [('Inspirar', 1), ('Expirar', 31)]),
    ('Dragao_Run', RUN_FRAMES, run, [('Passo direito', 1), ('Passo esquerdo', 17)]),
    ('Dragao_Attack', ATTACK_FRAMES, attack, [('Recuar o pescoço', 10), ('Bote', 18), ('Impacto', ATTACK_HIT),
                                              ('Rasgar', 28), ('Recuperar', 34)]),
    ('Dragao_Death', DEATH_FRAMES, death, [('Rugido de dor', 8), ('Joelhos cedem', 24), ('Impacto', DEATH_HIT)]),
]


def root_and_world(scene, rig):
    """The exporter wants a root object above the rig, and a world to light with."""
    root = bpy.data.objects.get('Dragão')
    if root is None:
        root = bpy.data.objects.new('Dragão', None)
        rig.users_collection[0].objects.link(root)
        rig.parent = root
    if scene.world is None:
        scene.world = bpy.data.worlds.new('Dragão - Mundo')
    scene.world.use_nodes = True


def main():
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    scene = bpy.data.scenes['Dragão']
    bpy.context.window.scene = scene
    rig = bpy.data.objects['Dragão - Rig']
    root_and_world(scene, rig)
    report = []
    for name, end, fn, markers in CLIPS:
        old = bpy.data.actions.get(name)
        if old:
            old.name = name + '_old'
        action = bake(scene, rig, name, end, lambda f, fn=fn: fn(rig, f), markers)
        action['loop'] = name.endswith(('Run', 'Idle'))
        if old:
            old.user_remap(action)
            bpy.data.actions.remove(old)
        if name.endswith('Death'):
            report.append(check_death(scene, rig, action))
        else:
            report.append(check(scene, rig, action, planted=not name.endswith('Run')))
    activate(rig, bpy.data.actions['Dragao_Idle'])
    scene.frame_set(1)
    print('DRAGON_ANIMATIONS', report, flush=True)
    if '--save' in args:
        bpy.ops.wm.save_mainfile(compress=True)
        print('SAVED', bpy.data.filepath, flush=True)
    elif '--save-copy' in args:
        path = args[args.index('--save-copy') + 1]
        bpy.ops.wm.save_as_mainfile(filepath=path, copy=True, compress=True)
        print('SAVED_COPY', path, flush=True)


def check_death(scene, rig, action):
    """A fall ends lying down, not where it began; the feet stay where it stood."""
    activate(rig, action)
    first, last = map(int, action.frame_range)
    drift = 0
    for frame in range(first, last + 1):
        scene.frame_set(frame)
        bpy.context.view_layer.update()
        assert all(math.isfinite(v) for pb in rig.pose.bones for row in pb.matrix for v in row)
        drift = max(drift, *((rig.pose.bones['Foot.' + s].matrix.translation - rig.data.bones['Foot.' + s].head_local).length
                             for s in 'LR'))
    assert drift < .0003, (action.name, 'feet slide', drift)
    return {'action': action.name, 'frames': [first, last], 'foot_drift': drift}


if __name__ == '__main__':
    main()
