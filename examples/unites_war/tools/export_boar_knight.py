"""Export the saved boar knight to a four-clip GLB and transparent, ground-anchored sprites.

blender -b fontes/cavaleiro_javali/cavaleiro_javali.blend --python-exit-code 1 --python tools/export_boar_knight.py

The GLB stays beside the .blend; the frames go to assets/unidades/cavaleiro_javali, the
fall in its queda/ folder. Then run tools/import_boar_knight.py for the Rust tables.
"""
import hashlib
import json
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector as V

CLIPS = ('Idle', 'Run', 'Attack', 'Death')
GAME = Path(__file__).resolve().parents[1] / 'assets/unidades/cavaleiro_javali'


def export(scene, rig, source_dir, out):
    meshes=[o for o in rig.children_recursive if o.type=='MESH']
    bpy.ops.object.select_all(action='DESELECT')
    for obj in [rig,*meshes]: obj.select_set(True)
    bpy.context.view_layer.objects.active=rig
    # The separated strips in the Blender timeline form a preview. Align them
    # at frame one only for the independent named glTF animation tracks.
    for track in rig.animation_data.nla_tracks:
        track.strips[0].frame_start=1
        track.strips[0].frame_end=bpy.data.actions[track.name].frame_range.y
    scene.frame_set(1)
    dest=source_dir/'cavaleiro_javali.glb'
    bpy.ops.export_scene.gltf(filepath=str(dest),use_selection=True,export_cameras=False,export_lights=False,
                              export_animation_mode='NLA_TRACKS',export_force_sampling=True,export_frame_range=False,
                              export_extras=True,export_all_influences=True)
    data=dest.read_bytes()
    doc=json.loads(data[20:20+int.from_bytes(data[12:16],'little')])
    assert doc['skins'] and {a['name'] for a in doc['animations']}==set(CLIPS)
    for a in doc['animations']:
        samplers=[doc['accessors'][s['input']] for s in a['samplers']]
        duration=max(s['max'][0] for s in samplers)-min(s['min'][0] for s in samplers)
        assert abs(duration-(bpy.data.actions[a['name']].frame_range.y-1)/30)<.0001,(a['name'],duration)
    for track in rig.animation_data.nla_tracks: track.mute=True
    camera=scene.camera
    direction=V((8,4,0)).normalized()
    camera.rotation_euler=direction.to_track_quat('-Z','Y').to_euler()
    right=camera.rotation_euler.to_matrix()@V((1,0,0))
    def activate(clip):
        action=bpy.data.actions[clip]
        rig.animation_data.action=action
        rig.animation_data.action_slot=action.slots[0]
        return action
    def bounds():
        graph=bpy.context.evaluated_depsgraph_get()
        lo=np.full(2,np.inf);hi=-lo
        for ob in meshes:
            ev=ob.evaluated_get(graph)
            coords=np.empty(len(ev.data.vertices)*3,dtype=np.float32)
            ev.data.vertices.foreach_get('co',coords)
            world=np.asarray(ev.matrix_world)
            xyz=coords.reshape(-1,3)@world[:3,:3].T+world[:3,3]
            horiz=xyz@np.asarray(right)
            lo=np.minimum(lo,[horiz.min(),xyz[:,2].min()])
            hi=np.maximum(hi,[horiz.max(),xyz[:,2].max()])
        return lo,hi
    spans={}
    for clip in CLIPS:
        act=activate(clip)
        n=int(act.frame_range.y)
        limits=[]
        for f in range(1,n+1):
            scene.frame_set(f)
            limits.append(bounds())
        if clip in ('Idle','Run'):
            assert np.allclose(limits[0],limits[-1],atol=.0001),clip
        if clip=='Death':
            assert abs(limits[-1][0][1])<.005 and np.allclose(limits[-1],limits[-6],atol=.001)
        spans[clip]=(np.min([b[0] for b in limits],axis=0),np.max([b[1] for b in limits],axis=0))
    height=4.55  # hoof to helmet, excluding the lance
    scene.render.resolution_x=scene.render.resolution_y=288
    scene.cycles.samples=20
    source=Path(bpy.data.filepath)
    info={'source':source.name,'source_sha256':hashlib.sha256(source.read_bytes()).hexdigest(),
          'size':288,'body_height':height,'fps':30,'facing':'right','clips':{}}
    for clip in CLIPS:
        action=activate(clip)
        extent=[spans[c] for c in (CLIPS[:3] if clip!='Death' else ('Death',))]
        lo=np.min([span[0] for span in extent],axis=0); hi=np.max([span[1] for span in extent],axis=0)
        cx,cz=(lo+hi)*.5
        canvas=float(max(hi-lo)*1.105)
        camera.data.ortho_scale=canvas
        camera.location=right*cx+V((0,0,cz))-direction*12
        end=int(action.frame_range.y)
        loop=bool(action['loop'])
        frames=set(range(1,end,3 if clip=='Idle' else 2))
        if not loop: frames.add(end)
        markers={m.name:m.frame for m in action.pose_markers}
        if 'Impacto' in markers: frames.add(markers['Impacto'])
        frames=sorted(frames)
        files=[]
        folder=out/'queda' if clip=='Death' else out
        folder.mkdir(parents=True,exist_ok=True)
        for i,f in enumerate(frames):
            filename=f'{clip.lower()}_{i:02}.png'
            scene.frame_set(f)
            scene.render.filepath=str(folder/filename)
            bpy.ops.render.render(write_still=True)
            files.append(filename)
        metadata={'seconds':(end-1)/30,'loop':loop,'source_frames':frames,'files':files,
                  'anchor_uv':[.5-cx/canvas,.5+cz/canvas],'canvas_height_ratio':canvas/height,
                  'canvas_blender_units':canvas,'markers':markers}
        if 'Impacto' in markers:
            metadata['impact_fraction']=(markers['Impacto']-1)/(end-1)
        if clip=='Run':
            metadata['stride_height_ratio']=1.08/.49/height
        info['clips'][clip]=metadata
    (out/'manifest.json').write_text(json.dumps(info,indent=2,ensure_ascii=False)+'\n')


if __name__=='__main__':
    export(bpy.context.scene,bpy.data.objects['Cavaleiro e javali'],Path(bpy.data.filepath).parent,GAME)
