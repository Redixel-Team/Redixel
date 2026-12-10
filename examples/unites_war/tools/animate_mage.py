"""Rig the saved mage and export Run and Attack. Run inside Blender on mago.blend."""
import math
import runpy
import tempfile
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
H = runpy.run_path(str(HERE / 'animate_goblin_units.py'))
Pose, rotation, smooth = (H[n] for n in ('Pose', 'rotation', 'smooth'))
V = Vector
I = Matrix.Identity(3)
UP = V((0, 0, 1))
AXIS = V((1, 0, -.213)).normalized()
STAFF = V((-.06, -.545, 1.51))
SIDES = [('L', -1, -.71), ('R', 1, .14)]
RUN_END, ATTACK_END = 25, 41


def skeleton(collection):
    rig = bpy.data.objects.new('Rig do mago', bpy.data.armatures.new('Esqueleto do mago'))
    collection.objects.link(rig)
    bones = [('Root',(0,0,0),(0,0,.25),None), ('Pelvis',(0,0,1.48),(0,0,1.76),'Root'),
             ('Chest',(0,0,1.76),(0,0,2.36),'Pelvis'), ('Head',(0,0,2.36),(0,0,3.10),'Chest'),
             ('Cape',(0,.22,2.15),(0,.31,.45),'Chest'), ('Staff',STAFF,STAFF+AXIS*.42,'Root')]
    for side,s,at in SIDES:
        def limb(name, head, tail, parent):
            bones.append((name+'.'+side, head, tail, parent))
        shoulder = V((s*.4,0,2.16))
        elbow = V((-.65 if s<0 else .59,-.19,1.86 if s<0 else 1.89))
        hand = STAFF + AXIS*at
        wrist = hand + V((.075,.09,.105))
        limb('Arm',shoulder,elbow,'Chest')
        limb('Forearm',elbow,wrist,'Arm.'+side)
        limb('Hand',wrist,hand,'Forearm.'+side)
        hip, knee, ankle = (s*.20,0,1.52), (s*.37,s*.075-.11,.83), (s*.50,s*.075,.22)
        limb('Thigh',hip,knee,'Pelvis')
        limb('Shin',knee,ankle,'Thigh.'+side)
        limb('Foot',ankle,(s*.545,s*.075-.23,.085),'Shin.'+side)
    H['add_bones'](rig,bones)
    return rig


def mix(a,b,t):
    return {a:1-t,b:t}


def skin(collection,rig):
    staff_group=collection.objects['Bastão de cinzas']
    for ob in list(collection.objects):
        if ob.type!='MESH':
            continue
        is_staff=ob.parent==staff_group
        world=ob.matrix_world.copy()
        ob.parent=rig
        ob.matrix_world=Matrix.Identity(4)
        ob.data.transform(world)
        # Bake garment thickness before deformation and GLB skin export.
        bpy.context.view_layer.objects.active=ob
        for mod in list(ob.modifiers):
            bpy.ops.object.modifier_apply(modifier=mod.name)
        center=sum((v.co for v in ob.data.vertices),V())/len(ob.data.vertices)
        side='L' if center.x<-.30 else 'R'
        name=ob.name.split('.')[0]
        if is_staff:
            bone='Staff'
        elif name in ('Capuz de cinzas','Vivo do capuz','Costura dos painéis','Máscara sob o capuz','Véu de granada','Olhar de brasa'):
            bone='Head'
        elif name in ('Luva de couro','Dedos sobre a empunhadura','Polegar'):
            bone='Hand.'+side
        elif name in ('Punho de linho','Orla do punho'):
            bone='Forearm.'+side
        elif name in ('Espaldeira de granada','Cravo de latão'):
            bone='Arm.'+side
        elif name in ('Sola','Bota'):
            bone='Foot.'+side
        elif name in ('Cano da bota','Correia da bota','Rebite da bota'):
            bone='Shin.'+side
        elif name in ('Faixa de cintura','Fivela de losango'):
            bone='Pelvis'
        elif name in ('Gola de linho','Broche da chama partida','Cordão de prata'):
            bone='Chest'
        else:
            bone=None
        if bone:
            weights=lambda p:{bone:1}
        elif name=='Gibão':
            weights=lambda p:mix('Pelvis','Chest',smooth((p.z-1.64)/.42))
        elif name=='Calças':
            weights=lambda p:mix('Shin.'+side,'Thigh.'+side,smooth((p.z-.69)/.30))
        elif name=='Manga rubra':
            arm=rig.data.bones['Arm.'+side]
            axis=(arm.tail_local-arm.head_local).normalized()
            weights=lambda p:mix('Arm.'+side,'Forearm.'+side,smooth(.5+(p-arm.tail_local).dot(axis)/.30))
        elif name=='Manto aberto de duas pontas':
            weights=lambda p:mix('Cape','Chest',smooth((p.z-1.72)/.52))
        elif name=='Escapulário fendido':
            leg='Thigh.L' if center.x<0 else 'Thigh.R'
            weights=lambda p:mix('Pelvis',leg,.80*smooth((1.65-p.z)/.68))
        else:
            raise ValueError('Unassigned mage mesh: '+name)
        H['bind_mesh'](ob,rig,weights)
    bpy.data.objects.remove(staff_group,do_unlink=True)


def limbs(p,side,bones,start,end,pole,rot):
    a,b,c=(n+'.'+side for n in bones)
    reached=p.limb(a,b,c,start,end,pole,rot,.999999)
    assert (reached-end).length<.002,(c,tuple(reached-end))


def swing_staff(p,offset,local_rotation,arm_open):
    chest=p.rots['Chest']
    rest=p.bones
    center=p.heads['Chest']+chest@(STAFF-rest['Chest'].head_local+offset)
    rot=chest@local_rotation
    # Constrain the rigid staff's center to both arms' reach. The two hand
    # targets retain their exact distance and orientation throughout the swing.
    arms=[]
    for side,s,_ in SIDES:
        arm=rest['Arm.'+side]
        shoulder=p.heads['Chest']+chest@(arm.head_local-rest['Chest'].head_local)
        grip=rot@(rest['Hand.'+side].head_local-STAFF)
        pole=chest@(arm.tail_local-arm.head_local+V((s*.07,-.08,.05))*arm_open)
        radius=(arm.length+rest['Forearm.'+side].length)*.998
        arms.append((side,shoulder,grip,pole,radius))
    for _ in range(16):
        for _,shoulder,grip,_,radius in arms:
            delta=center+grip-shoulder
            if delta.length>radius:
                center-=delta.normalized()*(delta.length-radius)
    p.place('Staff',center,rot)
    for side,shoulder,grip,pole,_ in arms:
        limbs(p,side,('Arm','Forearm','Hand'),shoulder,center+grip,pole,rot)


def run(rig,frame):
    p=Pose(rig)
    phase=(frame-1)/(RUN_END-1)
    wave=math.sin(math.tau*phase)
    double=math.sin(2*math.tau*phase)
    forward=V((-.79,-.61,0)).normalized()
    across=V((-forward.y,forward.x,0))
    pelvis=p.bones['Pelvis'].head_local
    p.place('Pelvis',pelvis+forward*.05+across*(.038*wave)+UP*(-.19-.062*double),rotation(z=-.60+.12*wave))
    p.child('Chest',rotation(x=.13,y=-.16,z=-.56-.16*wave))
    p.child('Head',rotation(y=-.035,z=-.34-.025*wave))
    p.child('Cape',rotation(x=.58+.08*double,y=-.43+.09*wave,z=-.53+.09*wave))
    for side,s,_ in SIDES:
        t=(phase+(.5 if s>0 else 0))%1
        stance=.42
        if t<stance:
            travel=.48-.96*t/stance
            lift,pitch=0,0
        else:
            u=(t-stance)/(1-stance)
            travel=-.48+.96*smooth(u)
            lift=.46*math.sin(math.pi*u)**1.12
            pitch=.40*math.sin(math.tau*u)*math.sin(math.pi*u)
        foot=across*(s*.195)+forward*travel+UP*(.22+lift)
        hip=p.child('Thigh.'+side)
        limbs(p,side,('Thigh','Shin','Foot'),hip,foot,forward+UP*.15,rotation(z=-.85)@rotation(x=pitch))
    swing_staff(p,V((.015*wave,.025,.12+.035*double)),rotation(y=.22+.075*wave,z=.11*wave),.65)
    return p


def attack(rig,frame):
    p=Pose(rig)
    # Counter-turn, high wind-up, accelerating diagonal sweep, then settle.
    keys=[(1,0,0),(6,-.15,0),(13,1,0),(17,1.08,0),(20,.50,.25),
          (24,0,1),(28,0,1.12),(33,0,.72),(41,0,0)]
    wind,follow=H['interpolate'](keys,frame)
    pelvis=p.bones['Pelvis'].head_local
    p.place('Pelvis',pelvis+V((.075*wind-.105*follow,.016*wind,-.10*abs(wind)-.12*follow)),
            rotation(z=.17*wind-.23*follow))
    p.child('Chest',rotation(y=.09*wind-.18*follow,z=.47*wind-.58*follow))
    p.child('Head',rotation(y=.035*wind-.08*follow,z=.09*wind-.15*follow))
    p.child('Cape',rotation(x=.16*wind+.18*follow,y=.08*wind-.20*follow,z=.21*wind-.28*follow))
    for side,s,_ in SIDES:
        hip=p.child('Thigh.'+side)
        knee=p.bones['Shin.'+side].head_local
        pole=knee-p.bones['Thigh.'+side].head_local
        foot=p.bones['Foot.'+side].head_local
        limbs(p,side,('Thigh','Shin','Foot'),hip,foot,pole+V((0,-.16,0))*(abs(wind)+follow),I)
    swing_staff(p,V((.10*wind-.17*follow,-.045*follow,.72*wind+.10*follow)),
                rotation(y=.70*wind-.67*follow,z=.18*wind-.21*follow),abs(wind)+follow)
    return p


def main():
    scene=bpy.context.scene
    out=Path(bpy.data.filepath).parent
    collection=scene.collection.children['Mago das Cinzas']
    root=bpy.data.objects.new('Mago animado',None)
    collection.objects.link(root)
    rig=skeleton(collection)
    rig.parent=root
    skin(collection,rig)
    scene.render.fps=30
    clips=[H['bake'](scene,rig,'Mago_Run',RUN_END,lambda f:run(rig,f),[('Apoio esquerdo',1),('Apoio direito',13)]),
           H['bake'](scene,rig,'Mago_Attack',ATTACK_END,lambda f:attack(rig,f),[('Preparação',6),('Cajado erguido',17),('Impacto',24),('Recuperação',33)])]
    print('MAGE_CHECK',H['validate'](scene,rig,clips),flush=True)
    H['activate'](rig,None)
    track=rig.animation_data.nla_tracks.new()
    track.name='Demonstração'
    for start,label,action,repeat in [(1,'CORRIDA',clips[0],3),(73,'ATAQUE',clips[1],1)]:
        strip=track.strips.new(label,start,action)
        strip.repeat=repeat
        strip.extrapolation='NOTHING'
        scene.timeline_markers.new(label,frame=start)
    scene.timeline_markers.new('IMPACTO',frame=96)
    scene.frame_start,scene.frame_end=1,113
    scene.camera.data.ortho_scale=5.55
    scene.frame_set(1)
    bpy.context.view_layer.objects.active=rig
    bpy.context.preferences.filepaths.save_version=0
    bpy.ops.wm.save_as_mainfile(filepath=str(out/'mago_animado.blend'),compress=True)
    export=runpy.run_path(str(HERE/'export_goblin_animations.py'))['export_glbs']
    export.__globals__['MODELS']=[(root.name,'Mago','mago_animado.glb')]
    with tempfile.TemporaryDirectory() as tmp:
        export(scene,out,str(Path(tmp)/'validation.json'))


if __name__=='__main__':
    main()
