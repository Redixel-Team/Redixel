"""Build the troops' Death clips from their saved rigs.

Run with blender -b -P this_file. To render sprites after editing the clips,
run blender -b quedas_de_campanha.blend -P this_file -- --sprites. Add -- --rust instead to
rewrite only the game's death.rs files from the saved manifests.
"""
import json
import math
import runpy
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector

HERE = Path(__file__).resolve().parent
FONTES = HERE.parent / 'fontes'
# The scene and each unit's death.glb; the frames go to the unit's queda/ folder.
OUT = FONTES / 'tropas' / 'quedas'


def game(folder):
    return HERE.parent / 'assets' / 'unidades' / folder / 'queda'
H = runpy.run_path(str(HERE / 'animate_goblin_units.py'))
V, R = Vector, H['rotation']
UP = V((0, 0, 1))
# Folder, object, original action prefix, direction of collapse, impact and last frame.
UNITS = [
    ('goblin_saqueador', 'Goblin Saqueador', '', (-.38,-.92), 21, 35),
    ('goblin_guardiao', 'Goblin Guardiao - Goblin Saqueador', 'Guardiao_', (.50,.87), 29, 46),
    ('goblin_arqueiro', 'Goblin Arqueiro - Goblin Saqueador', 'Arqueiro_', (.18,.98), 24, 39),
    ('ogro', 'Ogro - Corpo novo', 'Ogro_', (.04,1.0), 39, 58),
]


def append_units(scene,source,units):
    with bpy.data.libraries.load(str(source)) as (src,dst):
        dst.scenes=[s for s in src.scenes if s in ('Goblin Saqueador - Corrida','Unites War - Tropas animadas')]
        dst.actions=list(src.actions)
    loaded=dst.scenes[0]
    for folder,name,*_ in units:
        group=bpy.data.collections.new(folder)
        scene.collection.children.link(group)
        root=loaded.objects[name]
        for ob in [root,*root.children_recursive]:
            group.objects.link(ob)
            ob.hide_set(False)
        root.location=(0,0,0)
    for action in dst.actions:
        action.use_fake_user=True
    bpy.data.scenes.remove(loaded)


def shape(keys,t):
    return H['interpolate'](keys,t)


def motion(rig,seed,unit,frame):
    folder,_,_,(dx,dy),impact,end=unit
    ogre=folder=='ogro'
    guard=folder=='goblin_guardiao'
    archer=folder=='goblin_arqueiro'
    # Reaction and knee buckle precede acceleration. Secondary motion settles later.
    t=(frame-1)/(impact-1)
    recoil,buckle,loose=shape([(0,0,0,0),(.20,1,.15,.06),(.47,.46,1,.32),
        (1,0,.65,1),(1.23,0,.50,.84),(1.47,0,.28,.94),(3,0,.28,.94)],t)
    drop=min(1,max(0,(t-.24)/.76))
    turn=(1.54 if guard else 1.59)*drop**1.75
    after=max(0,t-1)
    bounce=math.sin(min(1,after/.28)*math.pi)*math.exp(-after*4) if after<.28 else 0
    turn+=(-.24 if folder=='goblin_saqueador' else .10)*H['smooth'](after/.31)
    turn-=bounce*(.12 if ogre else .17)
    lean=Matrix.Rotation(turn,3,V((-dy,dx,0)).normalized())
    edits={'Pelvis': R(x=.08*recoil-.12*buckle,z=(.19 if guard else -.16)*loose),
           'Spine':R(x=.21*buckle-.15*recoil,z=.13*recoil),
           'Chest':R(x=.13*buckle-.14*recoil,z=(-.18 if archer else .16)*loose),
           'Neck':R(x=-.17*recoil+.07*loose),
           'Head':R(x=-.26*recoil+.17*loose,y=.16*loose,z=-.18*loose)}
    for side,s in [('L',-1),('R',1)]:
        knee=buckle*(.82 if ogre else .66)*(1+s*.18)
        edits['Thigh.'+side]=R(x=-knee,y=-s*.13*loose)
        edits['Shin.'+side]=R(x=1.77*knee)
        edits['Foot.'+side]=R(x=-.77*knee+.12*s*loose)
        # Shield stays close; the archer's bow arm opens; the ogre's club lags.
        spread=(.24 if guard and s<0 else .66 if archer and s>0 else .43)
        edits['UpperArm.'+side]=R(x=-.18*recoil+(.30 if ogre else -.20)*loose,
                                   y=-s*(spread*loose+.19*recoil),z=s*.16*buckle)
        edits['Forearm.'+side]=R(x=-.36*recoil+.14*s*loose,y=-s*.14*loose)
        edits['Hand.'+side]=R(x=.13*s*loose,z=s*.16*loose)
    pose=H['Pose'](rig)
    for bone in rig.data.bones:
        name=bone.name
        m=seed[name].copy()
        if bone.parent:
            parent=bone.parent.name
            m=pose.targets[parent]@seed[parent].inverted_safe()@m
        origin=m.translation.copy()
        # Offsets are in armature space, before the final whole-body fall.
        if name in edits:
            m=edits[name].to_4x4()@m
            m.translation=origin
        pose.targets[name]=m
    # Keep the average ankle over its initial support while the knees give way.
    ankles=['Foot.L','Foot.R']
    support=sum((pose.targets[n].translation for n in ankles),V())*.5
    initial=sum((seed[n].translation for n in ankles),V())*.5
    pivot=V((initial.x,initial.y,0))
    size=rig.data.bones['Head'].head_local.z
    travel=V((dx,dy,0))*size*(.055*loose+.04*bounce)
    base=Matrix.Translation(pivot+travel)@lean.to_4x4()@Matrix.Translation(initial-support-pivot)
    for name in pose.targets:
        pose.targets[name]=base@pose.targets[name]
    return pose


def geometry(objects):
    graph=bpy.context.evaluated_depsgraph_get()
    for ob in objects:
        ev=ob.evaluated_get(graph)
        xyz=np.empty(len(ev.data.vertices)*3,dtype=np.float32)
        ev.data.vertices.foreach_get('co',xyz)
        m=np.asarray(ev.matrix_world)
        yield xyz.reshape(-1,3)@m[:3,:3].T+m[:3,3]


def settle_limbs(rig,floor,blend,folder):
    """Let elbows, knees and equipment settle after the torso first contacts the floor."""
    pose=H['Pose'](rig,{b.name:b.matrix for b in rig.pose.bones})
    height=rig.data.bones['Head'].head_local.z
    def turn(name,vector,z_component):
        axis=vector.normalized()
        flat=V((axis.x,axis.y,0))
        if flat.length<.02:
            flat=V((0,-1,0))
        z=max(-.93,min(.93,z_component))
        goal=flat.normalized()*math.sqrt(1-z*z)+UP*z
        q=axis.rotation_difference(goal)
        rot=Quaternion().slerp(q,blend).to_matrix().to_4x4()
        pivot=pose.targets[name].translation
        transform=Matrix.Translation(pivot)@rot@Matrix.Translation(-pivot)
        for b in [pose.bones[name],*pose.bones[name].children_recursive]:
            pose.targets[b.name]=transform@pose.targets[b.name]
    for s in ('L','R'):
        wrist=.21 if folder=='ogro' and s=='R' else .16 if folder=='goblin_guardiao' and s=='L' else .095
        for chain,levels in [(('Thigh','Shin','Foot'),(.09,.065)),(('UpperArm','Forearm','Hand'),(.12,wrist))]:
            names=[n+'.'+s for n in chain]
            for a,b,clearance in zip(names,names[1:],levels):
                head=pose.targets[a].translation
                shaft=pose.targets[b].translation-head
                turn(a,shaft,(floor+height*clearance-head.z)/shaft.length)
            end=names[-1]
            if end.startswith('Hand'):
                # The stave, blade and club all run up the forearm in the rest asset.
                axis=pose.targets[end].to_3x3()@pose.bones[end].matrix_local.to_3x3().inverted()@UP
            else:
                axis=pose.targets[end].to_3x3()@V((0,1,0))
            turn(end,axis,0)
    return pose


def author(scene,unit):
    folder,name,prefix,_,impact,end=unit
    root=scene.objects[name]
    rig=next(o for o in root.children_recursive if o.type=='ARMATURE')
    meshes=[o for o in root.children_recursive if o.type=='MESH']
    for track in list(rig.animation_data.nla_tracks):
        rig.animation_data.nla_tracks.remove(track)
    attack=bpy.data.actions[prefix+'Attack']
    H['activate'](rig,attack)
    scene.frame_set(int(attack.frame_range.x))
    seed={p.name:p.matrix.copy() for p in rig.pose.bones}
    action=H['bake'](scene,rig,folder+'_Death',end,lambda f:motion(rig,seed,unit,f),
                     [('Desequilíbrio',3),('Contato com o chão',impact),('Repouso',end-3)])
    # Use the actual deformed silhouettes, including the equipment, as the ground contact.
    bone=rig.pose.bones['Root']
    body=[o for o in meshes if any(k in o.name.lower() for k in ('rosto esculpido','anatomia macica','torso','tronco','cabeca do ogro','capa curta','tunica','cintura'))]
    assert body
    if folder=='ogro':
        trunk=next(o for o in body if 'Anatomia' in o.name)
        # The ogre's head, torso and limbs share one skin. Use the back and hips
        # as the resting plane so a hanging fist cannot prop up the whole rig.
        weights={group.index for group in trunk.vertex_groups if group.name in ('Chest','Spine','Pelvis','Head')}
        trunk_verts=[v.index for v in trunk.data.vertices if any(g.group in weights and g.weight>.75 for g in v.groups)]
        assert trunk_verts
    previous={}
    for f in range(1,end+1):
        scene.frame_set(f)
        if f>impact:
            if folder=='ogro':
                contact=next(geometry([trunk]))[trunk_verts,2].min()
            else:
                contact=min(pts[:,2].min() for pts in geometry(body))
            local_floor=(rig.matrix_world.inverted()@V((0,0,contact))).z
            blend=H['smooth']((f-impact)/(end-impact-4))
            settle_limbs(rig,local_floor,blend,folder).keyframe(f,previous)
            bpy.context.view_layer.update()
        z=min(pts[:,2].min() for pts in geometry(meshes))
        correction=rig.matrix_world.to_3x3().inverted()@V((0,0,-z))
        bone.location+=bone.bone.matrix_local.to_quaternion().inverted()@correction
        bone.keyframe_insert(data_path='location',frame=f,group='Root')
    action['loop']=False
    action['impact_frame']=impact
    H['activate'](rig,None)
    track=rig.animation_data.nla_tracks.new()
    track.name='Death'
    strip=track.strips.new('Death',1,action)
    strip.extrapolation='HOLD'
    scene.frame_set(end)
    return root,rig,meshes


def export_glb(scene,unit,root,rig):
    # Export the requested clip independently, at the character's local origin.
    path=OUT/unit[0]
    path.mkdir(parents=True,exist_ok=True)
    bpy.ops.object.select_all(action='DESELECT')
    for ob in [root,*root.children_recursive]:
        ob.select_set(True)
    bpy.context.view_layer.objects.active=rig
    scene.frame_set(1)
    output=path/'death.glb'
    bpy.ops.export_scene.gltf(filepath=str(output),use_selection=True,export_animation_mode='NLA_TRACKS',
        export_frame_range=False,export_force_sampling=True,export_extras=True,export_cameras=False,export_lights=False)
    data=output.read_bytes()
    doc=json.loads(data[20:20+int.from_bytes(data[12:16],'little')])
    assert [a['name'] for a in doc['animations']]==['Death'] and doc['skins']
    times=[doc['accessors'][s['input']] for s in doc['animations'][0]['samplers']]
    assert abs(max(t['max'][0] for t in times)-min(t['min'][0] for t in times)-(unit[-1]-1)/30)<.0001


def studio(scene):
    cam=bpy.data.objects.new('Vista das quedas',bpy.data.cameras.new('Ortográfica'))
    scene.collection.objects.link(cam)
    cam.data.type='ORTHO'
    scene.camera=cam
    direction=V((8,4,0)).normalized()
    cam.rotation_euler=direction.to_track_quat('-Z','Y').to_euler()
    for pos,energy,color in [((-5,-6,6),850,(1,.95,.84)),((5,-1,4),600,(.78,.88,1)),((2,5,6),950,(.92,1,.8))]:
        lamp=bpy.data.lights.new('Luz de estúdio','AREA')
        lamp.energy,lamp.color,lamp.size=energy,color,4
        ob=bpy.data.objects.new(lamp.name,lamp)
        scene.collection.objects.link(ob)
        ob.location=pos
        ob.rotation_euler=(V((0,0,2))-ob.location).to_track_quat('-Z','Y').to_euler()
    scene.world=bpy.data.worlds.new('Ambiente')
    scene.world.use_nodes=True
    bg=scene.world.node_tree.nodes.get('Background')
    bg.inputs['Color'].default_value=(.32,.38,.30,1)
    bg.inputs['Strength'].default_value=.6
    scene.render.engine='CYCLES'
    scene.cycles.samples=12
    scene.cycles.use_denoising=True
    scene.render.film_transparent=True
    scene.render.image_settings.color_mode='RGBA'
    scene.view_settings.exposure=.45
    scene.render.resolution_percentage=100
    return cam,direction


def sprites(scene,unit,meshes,cam,direction):
    folder,_,_,_,impact,end=unit
    out=game(folder)
    out.mkdir(parents=True,exist_ok=True)
    right=np.array(cam.rotation_euler.to_matrix()@V((1,0,0)))
    lo,hi=np.array([np.inf,np.inf]),np.array([-np.inf,-np.inf])
    frames=sorted(set([*range(1,end+1,2),impact,end]))
    for f in range(1,end+1):
        scene.frame_set(f)
        lowest=np.inf
        for pts in geometry(meshes):
            x=pts@right
            bottom=pts[:,2].min()
            lowest=min(lowest,bottom)
            lo=np.minimum(lo,[x.min(),bottom])
            hi=np.maximum(hi,[x.max(),pts[:,2].max()])
        assert abs(lowest)<.003,(folder,f,lowest)
    canvas=max(hi-lo)*1.10
    cx,cz=(lo+hi)*.5
    cam.location=-direction*12+V(right)*cx+UP*cz
    cam.data.ortho_scale=canvas
    pixels=256 if folder=='goblin_saqueador' else 192
    scene.render.resolution_x=scene.render.resolution_y=pixels
    names=[]
    for i,f in enumerate(frames):
        scene.frame_set(f)
        filename=f'death_{i:02}.png'
        scene.render.filepath=str(out/filename)
        bpy.ops.render.render(write_still=True)
        names.append(filename)
    metadata=dict(clip='Death',fps=30,source_frames=frames,files=names,seconds=(end-1)/30,
                  impact_frame=impact,loop=False,anchor_uv=[.5-cx/canvas,.5+cz/canvas],
                  canvas_blender_units=canvas,
                  canvas_height_ratio=canvas / {'ogro':5.26,'goblin_saqueador':2.5}.get(folder,3.2),size=pixels,facing='right')
    (out/'manifest.json').write_text(json.dumps(metadata,indent=2)+'\n')
    write_rust(out,metadata)


def write_rust(out,metadata):
    """The clip for the game: src/game/deaths.rs includes this file."""
    def number(v):
        value=f'{v:.7g}'
        return value if '.' in value or 'e' in value else value+'.0'
    rust='// Generated by tools/animate_troop_deaths.py from manifest.json.\n'
    rust+='DeathData {\n'
    rust+='    frames:              &['+', '.join(f'include_bytes!("{n}")' for n in metadata['files'])+'],\n'
    rust+='    source_frames:       &['+', '.join(str(f) for f in metadata['source_frames'])+'],\n'
    rust+=f"    seconds:             {number(metadata['seconds'])},\n"
    rust+=f"    impact_frame:        {metadata['impact_frame']},\n"
    rust+=f"    anchor:              [{number(metadata['anchor_uv'][0])}, {number(metadata['anchor_uv'][1])}],\n"
    rust+=f"    canvas_height_ratio: {number(metadata['canvas_height_ratio'])},\n"
    rust+=f"    pixels:              {metadata['size']},\n"
    rust+='}\n'
    (out/'death.rs').write_text(rust)


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene=bpy.context.scene
    scene.name='Quedas das tropas'
    scene.render.fps=30
    append_units(scene,FONTES/'goblin_saqueador/soldado_de_campanha.blend',UNITS[:1])
    append_units(scene,FONTES/'tropas/tropas_de_campanha.blend',UNITS[1:])
    bpy.context.view_layer.update()
    cam,direction=studio(scene)
    models=[author(scene,u) for u in UNITS]
    for unit,(root,rig,_) in zip(UNITS,models):
        export_glb(scene,unit,root,rig)
    # Spread the characters along the camera's horizontal axis for Blender playback.
    right=cam.rotation_euler.to_matrix()@V((1,0,0))
    for (root,_,_),x in zip(models,[.8,-3.7,7.8,-8.1]):
        root.location=right*x
    cam.data.ortho_scale=26.0
    cam.location=-direction*18+UP*2.32-right*1.25
    cam.rotation_euler=(direction-UP*.105).to_track_quat('-Z','Y').to_euler()
    cam.location.z+=18*.105
    scene.render.resolution_x,scene.render.resolution_y=1480,448
    scene.frame_start,scene.frame_end=1,64
    scene.frame_set(1)
    for unit in UNITS:
        scene.timeline_markers.new(unit[0]+' • chão',frame=unit[-2])
    for area in bpy.context.screen.areas:
        if area.type=='VIEW_3D':
            view=area.spaces.active
            view.shading.color_type='MATERIAL'
            view.overlay.show_overlays=False
            view.region_3d.view_perspective='CAMERA'
    OUT.mkdir(parents=True,exist_ok=True)
    bpy.context.preferences.filepaths.save_version=0
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT/'quedas_de_campanha.blend'),compress=True)
    if '--sprites' in sys.argv:
        export_saved_sprites(scene)


def export_saved_sprites(scene):
    direction=V((8,4,0)).normalized()
    cam=scene.camera
    cam.rotation_euler=direction.to_track_quat('-Z','Y').to_euler()
    models=[]
    for unit in UNITS:
        root=scene.objects[unit[1]]
        root.location=(0,0,0)
        meshes=[ob for ob in root.children_recursive if ob.type=='MESH']
        for ob in meshes:
            ob.hide_render=True
        models.append((unit,meshes))
    for unit,meshes in models:
        for ob in meshes:
            ob.hide_render=False
        sprites(scene,unit,meshes,cam,direction)
        for ob in meshes:
            ob.hide_render=True


if __name__=='__main__':
    if '--rust' in sys.argv:
        # Rewrite only death.rs from the saved manifests, without rendering.
        for unit in UNITS:
            write_rust(game(unit[0]),json.loads((game(unit[0])/'manifest.json').read_text()))
    elif '--sprites' in sys.argv and bpy.context.scene.name=='Quedas das tropas':
        export_saved_sprites(bpy.context.scene)
    else:
        main()
