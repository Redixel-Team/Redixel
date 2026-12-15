"""Export the dark spider's idle, bite and death as transparent game frames.

blender -b fontes/aranha/aranha.blend --python-exit-code 1 --python tools/export_spider.py

Uses the same camera direction, light rig and exposure as
tools/export_character_sprites.py, so the spider sits in the troops' world.
Writes assets/criaturas/aranha/{idle,run,attack,death}_NN.png, manifest.json and frames.rs.
The source file is never saved.
"""

import argparse
import hashlib
import json
import sys
from pathlib import Path

import bpy
from mathutils import Vector as V

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / 'assets/criaturas/aranha'
SCENE = 'Aranha - Dark'
RIG = 'Aranha rig'
# The game sizes the spider by this model height (the top of its back spines).
BODY_HEIGHT = 2.34


def setup(scene, size, samples):
    camera = bpy.data.objects.new('Export - Camera', bpy.data.cameras.new('Export - Camera'))
    scene.collection.objects.link(camera)
    scene.camera = camera
    camera.data.type = 'ORTHO'
    camera.rotation_euler = V((8, 4, 0)).to_track_quat('-Z', 'Y').to_euler()
    for ob in scene.objects:
        ob.hide_render = True
    camera.hide_render = False
    scene.render.engine = 'CYCLES'
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.device = 'CPU'
    prefs = bpy.context.preferences.addons['cycles'].preferences
    try:
        prefs.compute_device_type = 'OPTIX'
        prefs.refresh_devices()
        devices = [d for d in prefs.devices if d.type == 'OPTIX']
        if devices:
            for d in prefs.devices:
                d.use = d in devices
            scene.cycles.device = 'GPU'
    except (TypeError, RuntimeError):
        pass
    scene.render.resolution_x = scene.render.resolution_y = size
    scene.render.resolution_percentage = 100
    scene.render.film_transparent = True
    scene.render.image_settings.file_format = 'PNG'
    scene.render.image_settings.color_mode = 'RGBA'
    scene.render.image_settings.color_depth = '8'
    scene.render.image_settings.compression = 80
    # A touch brighter than the troops: the carapace is near black.
    scene.view_settings.exposure = .85
    scene.world.use_nodes = True
    bg = scene.world.node_tree.nodes['Background']
    bg.inputs['Color'].default_value = (.32, .38, .30, 1)
    bg.inputs['Strength'].default_value = .6
    for i, (position, energy, color) in enumerate([
        ((-5, -6, 6), 850, (1, .95, .84)), ((5, -1, 4), 600, (.78, .88, 1)), ((2, 5, 6), 950, (.92, 1, .8)),
    ]):
        data = bpy.data.lights.new('Export - Light ' + str(i), 'AREA')
        data.energy, data.color, data.size = energy, color, 4
        ob = bpy.data.objects.new(data.name, data)
        scene.collection.objects.link(ob)
        ob.location = position
        ob.rotation_euler = (V((0, 0, 2)) - ob.location).to_track_quat('-Z', 'Y').to_euler()
    return camera


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--samples', type=int, default=16)
    parser.add_argument('--size', type=int, default=256)
    argv = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    args = parser.parse_args(argv)
    source = Path(bpy.data.filepath)
    source_hash = hashlib.sha256(source.read_bytes()).hexdigest()
    scene = bpy.data.scenes[SCENE]
    bpy.context.window.scene = scene
    camera = setup(scene, args.size, args.samples)
    right = camera.rotation_euler.to_matrix() @ V((1, 0, 0))
    rig = scene.objects[RIG]
    objects = [o for o in rig.children_recursive if o.type == 'MESH']
    for ob in objects:
        ob.hide_render = False

    actions = {c: bpy.data.actions['Aranha_' + c.capitalize()] for c in ('idle', 'run', 'attack', 'death')}
    ends = {c: int(a.frame_range[1]) for c, a in actions.items()}
    marks = {c: next(m.frame for m in actions[c].pose_markers if m.name == 'Impacto') for c in ('attack', 'death')}
    clips = {
        'idle': list(range(1, ends['idle'], 4)),
        # The last frame of the walk repeats the first.
        'run': list(range(1, ends['run'], 2)),
        'attack': sorted({*range(1, ends['attack'] + 1, 2), marks['attack'], ends['attack']}),
        'death': sorted({*range(1, ends['death'] + 1, 2), marks['death'], ends['death']}),
    }

    def set_pose(clip, frame):
        rig.animation_data.action = actions[clip]
        if hasattr(rig.animation_data, 'action_slot'):
            rig.animation_data.action_slot = actions[clip].slots[0]
        scene.frame_set(frame)
        bpy.context.view_layer.update()

    bounds = []
    for clip, frames in clips.items():
        for frame in frames:
            set_pose(clip, frame)
            graph = bpy.context.evaluated_depsgraph_get()
            for ob in objects:
                ev = ob.evaluated_get(graph)
                bounds.extend((p.dot(right), p.z) for c in ev.bound_box for p in [ev.matrix_world @ V(c)])
    lo = [min(p[i] for p in bounds) for i in (0, 1)]
    hi = [max(p[i] for p in bounds) for i in (0, 1)]
    canvas = max(hi[i] - lo[i] for i in (0, 1)) * 1.08
    cx, cz = [(lo[i] + hi[i]) / 2 for i in (0, 1)]
    camera.location = V((-8, -4, cz)) + right * cx
    camera.data.ortho_scale = canvas
    # The ground point under the body centre, in image space from the top left.
    anchor = [.5 - cx / canvas, .5 + cz / canvas]

    files = {}
    for clip, frames in clips.items():
        files[clip] = []
        for i, frame in enumerate(frames):
            set_pose(clip, frame)
            name = f'{clip}_{i:02}.png'
            scene.render.filepath = str(OUT / name)
            bpy.ops.render.render(write_still=True)
            files[clip].append(name)
        print('SPIDER_CLIP', clip, len(frames), flush=True)

    def times(clip):
        return [(f - 1) / (ends[clip] - 1) for f in clips[clip]]

    metadata = {
        'source_sha256': source_hash, 'blender_version': bpy.app.version_string, 'size': args.size,
        'anchor_uv': anchor, 'canvas_height_ratio': canvas / BODY_HEIGHT,
        'idle_seconds': (ends['idle'] - 1) / 30, 'run_seconds': (ends['run'] - 1) / 30,
        'stride_height_ratio': float(actions['run']['stride_height_ratio']), 'attack_seconds': (ends['attack'] - 1) / 30,
        'death_seconds': (ends['death'] - 1) / 30,
        'hit_fraction': (marks['attack'] - 1) / (ends['attack'] - 1),
        'death_impact_fraction': (marks['death'] - 1) / (ends['death'] - 1),
        'attack_times': times('attack'), 'death_times': times('death'), 'files': files,
        'facing': 'right',
    }
    (OUT / 'manifest.json').write_text(json.dumps(metadata, indent=2) + '\n')

    def number(v):
        value = f'{v:.7g}'
        return value if '.' in value or 'e' in value else value + '.0'

    def pngs(clip):
        return '&[' + ', '.join(f'include_bytes!("{f}")' for f in files[clip]) + ']'

    rust = '// Generated by tools/export_spider.py.\nSpiderData {\n'
    for clip in clips:
        rust += f'    {clip}: {pngs(clip)},\n'
    for key in ('attack_times', 'death_times'):
        rust += f'    {key}: &[' + ', '.join(map(number, metadata[key])) + '],\n'
    for key in ('idle_seconds', 'run_seconds', 'stride_height_ratio', 'attack_seconds', 'death_seconds', 'hit_fraction', 'death_impact_fraction',
                'canvas_height_ratio'):
        rust += f'    {key}: {number(metadata[key])},\n'
    rust += f'    anchor: [{number(anchor[0])}, {number(anchor[1])}],\n    pixels: {args.size},\n}}\n'
    (OUT / 'frames.rs').write_text(rust)
    assert hashlib.sha256(source.read_bytes()).hexdigest() == source_hash
    print('SPIDER_EXPORTED', json.dumps({k: v for k, v in metadata.items() if k != 'files'}), flush=True)


if __name__ == '__main__':
    main()
