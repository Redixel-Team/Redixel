"""Build the mounted goblin from the campaign guard. Run with blender -b -P this_file."""
import math
import runpy
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector as V

HERE = Path(__file__).resolve().parent
FONTES = HERE.parent / 'fontes'
OUT = FONTES / 'cavaleiro_javali'
MODEL = runpy.run_path(str(HERE / 'build_goblin_units.py'))
ANIM = runpy.run_path(str(HERE / 'animate_goblin_units.py'))
Mesh, Parts, material = (MODEL[k] for k in ('Mesh', 'Parts', 'material'))
Pose, R, bake, activate = (ANIM[k] for k in ('Pose', 'rotation', 'bake', 'activate'))
I = Matrix.Identity(3)
UP = V((0, 0, 1))
TAU = math.tau
BODY = V((0, .03, 1.43))
POLL = V((0, -.91, 1.78))
SEAT = V((0, .32, 1.37))  # offset from the humanoid rig's rest pelvis
LEG_PHASE = {'FL': .06, 'FR': .22, 'HL': .56, 'HR': .72}
CLIPS = {'Idle': 61, 'Run': 25, 'Attack': 37, 'Death': 55}


def import_rider(scene):
    source = FONTES/'tropas/tropas_de_campanha.blend'
    with bpy.data.libraries.load(str(source)) as (_, dst):
        dst.scenes = ['Unites War - Tropas animadas']
    original = dst.scenes[0]
    root = original.objects['Goblin Guardiao - Goblin Saqueador']
    rig = next(ob for ob in root.children_recursive if ob.type == 'ARMATURE')
    group = bpy.data.collections.new('Cavaleiro - goblin de campanha')
    scene.collection.children.link(group)
    group.objects.link(rig)
    rig.animation_data_clear()
    rig.parent = None
    rig.matrix_world = Matrix.Identity(4)
    rig.hide_set(False)
    rig.hide_render = False
    rig.name = 'Cavaleiro e javali'
    for bone in rig.pose.bones:
        bone.matrix_basis = Matrix.Identity(4)
    for ob in list(root.children_recursive):
        if ob.type != 'MESH':
            continue
        if any(k in ob.name.lower() for k in ('escudo','espada','junta das tabuas','umbo','empunhadura traseira','asa de bronze','marca do cla')):
            continue
        transform = ob.matrix_parent_inverse @ ob.matrix_basis
        group.objects.link(ob)
        ob.parent = rig
        ob.matrix_parent_inverse = Matrix.Identity(4)
        ob.matrix_basis = transform
        ob.hide_set(False)
        ob.hide_render = False
        ob.name = ob.name.replace('Goblin Guardiao - ', '').replace('Guardiao - ', '')
    bpy.data.scenes.remove(original)
    for action in list(bpy.data.actions):
        bpy.data.actions.remove(action)
    bpy.data.orphans_purge(do_recursive=True)
    return rig


def leg_points(key):
    sign = -1 if key[-1]=='L' else 1
    front = key[0]=='F'
    x = sign*(.44 if front else .43)
    y = -.77 if front else 1.01
    hip = V((x,y,1.63 if front else 1.48))
    joint = V((x*1.12,y+(.32 if front else -.46),.90 if front else .97))
    ankle = V((x*1.14,y+(.015 if front else .18),.27))
    return hip,joint,ankle


def add_bones(rig):
    bpy.context.view_layer.objects.active = rig
    rig.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT')
    bones = rig.data.edit_bones
    def add(name,head,tail,parent=None):
        b=bones.new(name)
        b.head,b.tail=V(head),V(tail)
        if parent: b.parent=bones[parent]
    add('Conjunto',(0,0,0),(0,0,.4))
    bones['Root'].parent=bones['Conjunto']
    add('Javali',BODY,BODY+V((0,-.6,0)),'Conjunto')
    add('Focinho',POLL,(0,-2.25,1.18),'Javali')
    for s in (-1,1):
        add(f'Orelha{s}',(s*.4,-1.19,1.95),(s*.66,-1.12,2.45),'Focinho')
        add(f'Redea{s}',(s*.43,-1.78,1.37),(s*.43,-.78,1.37),'Javali')
    add('Cauda',(0,1.48,1.65),(.12,1.97,1.05),'Javali')
    for key in LEG_PHASE:
        hip,joint,ankle=leg_points(key)
        add('Coxa'+key,hip,joint,'Javali')
        add('Canela'+key,joint,ankle,'Coxa'+key)
        add('Casco'+key,ankle,ankle+V((0,-.22,-.15)),'Canela'+key)
    tie=bones['Hand.L'].head+V((-.012,-.055,1.72))
    add('Flamula',tie,tie+V((0,.48,-.02)),'Hand.L')
    bpy.ops.object.mode_set(mode='OBJECT')


def tube(parts,name,points,radii,mat,bone,sides=9):
    mesh=Mesh()
    for a,b,r,tip in zip(points,points[1:],radii,radii[1:]):
        mesh.branch(a,b,r,tip,sides=sides)
    return parts.obj(mesh,name,[mat],bone,smooth=True)


def cloven_hoof(parts,key,ankle,side,hoof):
    mesh=Mesh()
    rows=[]
    # A flat sole, sloped toe and inward heel on each half of the cloven hoof.
    for z,rx,ry,dy in [(-.266,.066,.137,-.103),(-.224,.079,.17,-.110),
                         (-.12,.074,.139,-.075),(-.040,.048,.082,-.012)]:
        row=[]
        for j in range(10):
            a=TAU*j/10
            row.append(ankle+V((side*.063+rx*math.cos(a)+side*.022*max(0,-math.sin(a)),
                                dy+ry*math.sin(a),z)))
        rows.append(row)
    for a,b in zip(rows,rows[1:]):
        for j in range(10):
            n=(j+1)%10
            mesh.polygon([a[j],a[n],b[n],b[j]])
    mesh.polygon(rows[0][::-1]);mesh.polygon(rows[-1])
    return parts.obj(mesh,'Casco fendido '+key+str(side),[hoof],'Casco'+key,bevel=.009)


def build_mount(scene,rig):
    p=Parts('Montaria',scene,rig,rig)
    fur,cheek,mane,brown,tan,horn,hoof,eye,amber,steel,brass,red,trim,wood=[
        material(name,rgb,rough,metal) for name,rgb,rough,metal in [
            ('Pelo castanho',(99,66,48),.94,0),('Pelo dourado',(144,99,64),.93,0),
            ('Cerdas de carvão',(56,43,38),.94,0),('Couro encerado',(82,45,34),.72,0),
            ('Focinho terroso',(147,96,77),.82,0),('Marfim das presas',(225,203,154),.50,0),
            ('Cascos de ardósia',(51,48,45),.53,0),('Olho escuro',(34,23,18),.30,0),
            ('Íris âmbar',(221,152,51),.29,0),('Aço da cavalaria',(99,118,119),.37,.63),
            ('Bronze da cavalaria',(197,148,68),.45,.55),('Lã cor de vinho',(131,49,49),.92,0),
            ('Orla de ocre',(207,158,78),.78,.04),('Freixo oleado',(123,83,47),.75,0)]]
    # One continuous, skinned hide from the heavy rump through the withers to the snout.
    profiles=[(1.65,1.45,.12,.20),(1.47,1.46,.45,.53),(1.15,1.46,.63,.70),
              (.63,1.49,.69,.79),(.10,1.54,.72,.82),(-.42,1.63,.76,.89),
              (-.82,1.66,.71,.91),(-1.08,1.63,.61,.75),(-1.30,1.56,.55,.59),
              (-1.58,1.46,.47,.48),(-1.84,1.34,.34,.35),(-2.12,1.26,.265,.24),
              (-2.34,1.24,.255,.195)]
    mesh=Mesh()
    rows=[]
    for y,z,rx,rz in profiles:
        ring=[]
        for j in range(24):
            a=TAU*j/24
            ring.append(V((rx*math.cos(a)*(1-.11*math.sin(a)),y,z+rz*math.sin(a))))
        rows.append(ring)
    for k,(a,b) in enumerate(zip(rows,rows[1:])):
        for j in range(24):
            n=(j+1)%24
            mesh.polygon([a[j],a[n],b[n],b[j]],0)
    mesh.polygon(rows[0][::-1]);mesh.polygon(rows[-1])
    hide=p.obj(mesh,'Pelagem contínua',[fur],smooth=True)
    # The jaw and forehead bend together while the shoulder stays on the body.
    for name in ('Javali','Focinho'): hide.vertex_groups.new(name=name)
    for v in hide.data.vertices:
        w=max(0,min(1,(-v.co.y-.83)/.50))
        for name,weight in [('Javali',1-w),('Focinho',w)]:
            if weight: hide.vertex_groups[name].add([v.index],weight,'REPLACE')
    # The rider watches the charge over the near cheek, readable from the side camera.
    for sign,label in [(-1,'Esquerdo'),(1,'Direito')]:
        pupil=scene.objects['Pupila '+label]
        pupil.location+=V((sign*.081,-.015,.002))
        pupil.scale*=1.11
    mod=hide.modifiers.new('Esqueleto','ARMATURE');mod.object=rig
    sub=hide.modifiers.new('Curva do dorso','SUBSURF');sub.levels=1
    p.oval('Mandíbula',(0,-1.79,1.13),(.348,.58,.21),fur,'Focinho')
    p.oval('Disco nasal',(0,-2.36,1.245),(.278,.115,.19),tan,'Focinho')
    for s in (-1,1):
        p.oval(f'Narina{s}',(s*.122,-2.457,1.27),(.064,.023,.058),eye,'Focinho')
        p.oval(f'Olhal{s}',(s*.466,-1.57,1.67),(.069,.131,.11),mane,'Focinho')
        p.oval(f'Olho{s}',(s*.514,-1.61,1.68),(.040,.075,.066),amber,'Focinho')
        p.oval(f'Pupila{s}',(s*.546,-1.632,1.682),(.015,.037,.045),eye,'Focinho')
        tube(p,f'Sobrancelha{s}',[(s*.47,-1.72,1.74),(s*.51,-1.57,1.79),(s*.54,-1.42,1.81)],
             [.031,.065,.025],fur,'Focinho')
        tube(p,f'Presa curva{s}',[(s*.30,-1.91,1.13),(s*.43,-1.99,1.14),
             (s*.57,-2.01,1.25),(s*.63,-1.99,1.39),(s*.64,-1.925,1.54)],
             [.106,.093,.072,.046,.003],horn,'Focinho',12)
        # Short locks lie along the sloping cheeks, growing back from the muzzle.
        locks=Mesh()
        def cheek_point(y,z,offset=0):
            for a,b in zip(profiles,profiles[1:]):
                if b[0]<=y<=a[0]:
                    t=(y-a[0])/(b[0]-a[0])
                    cz,rx,rz=[a[k]+t*(b[k]-a[k]) for k in (1,2,3)]
                    v=max(-.98,min(.98,(z-cz)/rz))
                    width=rx*math.sqrt(1-v*v)*(1-.11*v)
                    return V((s*(width+offset),y,z))
            raise ValueError(y)
        for j in range(7):
            y=-1.77+.088*j
            z=1.41+.07*math.sin(j*.75)
            tip=cheek_point(y+.10,z-.14-.028*(j%2),.035)
            a=cheek_point(y-.045,z,.005)
            b=cheek_point(y+.095,z+.05,.005)
            ridge=cheek_point(y+.055,z-.045,.045)
            locks.polygon([a,b,ridge],1);locks.polygon([a,ridge,tip],0);locks.polygon([ridge,b,tip],1)
        p.obj(locks,f'Suíças eriçadas{s}',[fur,cheek],'Focinho')
        # Folded ears, a russet inner surface and a dark leading edge.
        ear=Mesh()
        outline=[(s*.32,-1.30,1.96),(s*.55,-1.38,2.03),(s*.75,-1.10,2.50),
                 (s*.43,-1.01,2.29),(s*.28,-1.08,2.07)]
        for j,a in enumerate(outline):
            b=outline[(j+1)%len(outline)]
            ear.polygon([a,b,(s*.47,-1.235,2.13)],1 if j in (1,2) else 0)
            ear.polygon([b,a,(s*.45,-1.06,2.13)],0)
        p.obj(ear,f'Orelha dobrada{s}',[fur,tan],f'Orelha{s}')
        tube(p,f'Cabeçada{s}',[(s*.39,-1.11,2.11),(s*.57,-1.30,1.77),(s*.51,-1.52,1.46),
              (s*.38,-1.83,1.35)], [.052,.060,.052,.039],brown,'Focinho')
        p.oval(f'Argola do freio{s}',(s*.416,-1.79,1.39),(.046,.085,.084),brass,'Focinho')
        # A linearly stretchable rein with slack sculpted into its midpoint.
        pts=[(s*.43,-1.78+t,1.37-.16*math.sin(math.pi*t)) for t in (0,.22,.5,.78,1)]
        tube(p,f'Rédea de couro{s}',pts,[.025]*5,brown,f'Redea{s}')
    tube(p,'Cauda eriçada',[(0,1.46,1.66),(.09,1.74,1.58),(.15,1.88,1.32),(.16,1.99,1.13)],
         [.085,.064,.037,.019],fur,'Cauda')
    p.oval('Pincel da cauda',(.16,1.98,1.13),(.078,.082,.16),mane,'Cauda')
    # Layered bristles form the hooked ridge characteristic of a mature wild boar.
    crest=Mesh()
    for i in range(13):
        y=-1.36+i*.087
        z=2.09+.49*math.sin((i+1)/16*math.pi)
        for j in (-1,0,1):
            x=j*.13
            start=V((x,y,z-.145-.055*abs(j)))
            tip=start+V((j*.08,.19,.26+.06*math.sin(i*1.7)-.045*abs(j)))
            w=.084
            for a,b in [((-w,-.07),(w,-.07)),((w,-.07),(w,.08)),((w,.08),(-w,.08)),((-w,.08),(-w,-.07))]:
                crest.polygon([start+V((*a,0)),start+V((*b,0)),tip],int((i+j)%5==0))
    p.obj(crest,'Crista de cerdas',[mane,cheek],'Javali')
    for key in LEG_PHASE:
        hip,knee,ankle=leg_points(key)
        f=key[0]=='F'
        # The shoulder and haunch taper into the joint, nesting inside the hide.
        muscle=Mesh()
        axis=knee-hip
        across=V((1,0,0))
        cross=axis.normalized().cross(across).normalized()
        rings=[]
        for along,width,thick in [(-.13,.17,.17),(.14,.32,.32),(.42,.30,.32 if f else .38),
                                  (.70,.22,.24),(1,.143,.146)]:
            center=hip+along*axis
            rings.append([center+across*(width*math.cos(TAU*j/14))+cross*(thick*math.sin(TAU*j/14)) for j in range(14)])
        for a,b in zip(rings,rings[1:]):
            for j in range(14): muscle.polygon([a[j],a[(j+1)%14],b[(j+1)%14],b[j]])
        muscle.polygon(rings[0][::-1]);muscle.polygon(rings[-1])
        p.obj(muscle,'Músculo '+key,[fur],'Coxa'+key,smooth=True)
        p.oval('Joelho '+key,knee,(.16,.17,.17),fur,'Canela'+key)
        hock=knee.lerp(ankle,.55)+V((0,.045 if f else .13,.035))
        tube(p,'Jarrete '+key,[knee,hock,ankle],[.145,.124,.083],cheek,'Canela'+key,12)
        p.oval('Coroa do casco '+key,ankle+V((0,-.012,-.019)),(.100,.105,.084),cheek,'Casco'+key)
        for side in (-1,1):
            cloven_hoof(p,key,ankle,side,hoof)
    # Scalloped saddle blanket fits the back and hangs down the two visible flanks.
    for s in (-1,1):
        mesh=Mesh()
        for k in range(12):
            y=-.37+k*.11
            def section(y,k):
                return [V((s*x,y,z)) for x,z in [(.02,2.39),(.42,2.29),(.64,2.06),
                        (.72,1.73-.06*(k%2)),(.724,1.67-.06*(k%2))]]
            a,b=section(y,k),section(y+.11,k+1)
            for j in range(4):mesh.polygon([a[j],b[j],b[j+1],a[j+1]],int(j==3))
        obj=p.obj(mesh,'Manta de cavalaria '+str(s),[red,trim],'Javali',smooth=True)
        obj.modifiers.new('Tecido','SOLIDIFY').thickness=.019
        # Box stitch and the paired tusk emblem on the saddlecloth.
        for k in range(2):
            tube(p,'Presa bordada '+str(s),[(s*.725,.42-k*.18,1.83),(s*.72,.36-k*.18,1.87),
                 (s*.698,.33-k*.18,1.97)],[.014,.026,.006],trim,'Javali')
        for y in (-.17,.65):
            pts=[(s*.48,y,2.24),(s*.70,y-.02,1.96),(s*.75,y-.04,1.66),(s*.68,y-.04,1.27),(s*.45,y-.02,1.02)]
            tube(p,'Cilha '+str(s),pts,[.055]*5,brown,'Javali')
            p.oval('Fivela '+str(s),(s*.76,y-.04,1.70),(.028,.085,.078),brass,'Javali')
    p.oval('Assento',(0,.33,2.35),(.50,.54,.13),brown,'Javali')
    for y in (-.10,.78): p.oval('Arção',(0,y,2.40),(.47,.115,.16),brown,'Javali')
    for side,sgn in [('L',-1),('R',1)]:
        bone='Foot.'+side
        ankle=rig.data.bones[bone].head_local
        shoe=[ankle+V((sgn*.091,-.10,.095)),ankle+V((sgn*.155,-.14,-.12)),
              ankle+V((sgn*.14,-.24,-.20)),ankle+V((-sgn*.12,-.24,-.20)),
              ankle+V((-sgn*.12,-.14,-.12)),ankle+V((-sgn*.05,-.10,.095))]
        tube(p,'Estribo '+side,shoe,[.024]*len(shoe),brass,bone)
    # The left hand couches a lance. The right hand gathers both reins.
    grip=rig.data.bones['Hand.L'].head_local+V((-.012,-.055,-.04))
    pts=[grip+UP*h for h in (-.68,-.61,1.82,2.03)]
    shaft=Mesh()
    rings=[[pt+V((radius*math.cos(TAU*j/12),radius*math.sin(TAU*j/12),0)) for j in range(12)]
           for pt,radius in zip(pts,[.045,.059,.043,.031])]
    for a,b in zip(rings,rings[1:]):
        for j in range(12): shaft.polygon([a[j],a[(j+1)%12],b[(j+1)%12],b[j]])
    shaft.polygon(rings[0][::-1]);shaft.polygon(rings[-1])
    p.obj(shaft,'Haste da lança',[wood],'Hand.L',smooth=True)
    tube(p,'Empunhadura', [grip-UP*.18,grip+UP*.17],[.072,.068],brown,'Hand.L')
    for h in (-.18,.17,1.65,1.88):
        tube(p,'Virola',[grip+UP*h,grip+UP*(h+.045)],[.065,.063],brass,'Hand.L')
    blade=Mesh()
    base=grip+UP*1.92
    rim=[base+V((0,0,-.09)),base+V((-.14,0,.13)),base+V((0,0,.61)),base+V((.14,0,.13))]
    for j,a in enumerate(rim):
        b=rim[(j+1)%4]
        for k in (-1,1):blade.polygon([a,b,base+V((0,k*.052,.16))],int(j%2==0))
    p.obj(blade,'Ponta de folha',[steel,horn],'Hand.L')
    # The pennant pivots at its binding on the lance.
    banner=Mesh()
    origin=grip+UP*1.76
    for j in range(5):
        t=j/5
        def ends(t):
            wave=.044*math.sin(7*t)
            return [origin+V((wave,.76*t,-.07*t)), origin+V((wave,.76*t,-.35+.28*t))]
        a,b=ends(t),ends((j+1)/5)
        panel=[a[0],b[0],a[1]] if j==4 else [a[0],b[0],b[1],a[1]]
        banner.polygon(panel,int(j==1))
    p.obj(banner,'Flâmula do clã',[red,trim],'Flamula')
    return p


def ease(x):
    x=max(0,min(1,x))
    return x*x*(3-2*x)


def curve(points,f):
    for (a,v),(b,w) in zip(points,points[1:]):
        if f<=b: return v+(w-v)*ease((f-a)/(b-a))
    return points[-1][1]


def pose_for(rig,rider_names,clip,f):
    p=Pose(rig)
    t=(f-1)/(CLIPS[clip]-1)
    phase=t*TAU
    run=clip=='Run'
    dying=clip=='Death'
    breathing=math.sin(phase) if clip=='Idle' else 0
    attack=clip=='Attack'
    # The boar rears back and holds, then charges head-down into the blow;
    # after the impact it tosses its tusks up and the whole mount shudders.
    wind=curve([(1,0),(10,1),(14,1.05),(18,0),(37,0)],f) if attack else 0
    thrust=curve([(1,0),(12,0),(19,1),(24,.85),(37,0)],f) if attack else 0
    gore=curve([(1,0),(19,0),(22,1),(27,0),(37,0)],f) if attack else 0
    shudder=.5*math.sin((f-19)*2.6)*math.exp(-(f-19)/2) if attack and f>19 else 0
    fall=ease((f-6)/24) if dying else 0
    slide=ease((f-14)/24) if dying else 0
    rest=ease((f-23)/20) if dying else 0
    rebound=(math.sin(math.pi*min(1,max(0,(f-30)/9))) if dying and 30<f<39 else 0)
    bob=.086*math.cos(phase*2)-.048 if run else .018*breathing
    pitch=(.090*math.sin(phase) if run else .018*breathing)-.16*wind+.20*thrust-.10*gore+.03*shudder
    body=BODY+V((0,.22*wind-.42*thrust,bob+.10*wind-.12*thrust+.02*shudder-.54*fall+.045*rebound))
    rot=R(x=pitch-.10*fall,y=-1.48*fall+.07*rebound)
    p.place('Javali',body,rot)
    nod=(.087*math.cos(phase+.4) if run else .055*breathing)+.28*wind-.42*thrust+.55*gore+.12*fall
    p.child('Focinho',rot@R(x=nod,z=.045*breathing))
    for s in (-1,1):
        twitch=.12*math.sin(phase+(s+1)*.6) if clip in ('Idle','Run') else 0
        p.child(f'Orelha{s}',p.rots['Focinho']@R(x=twitch+fall*.18-.20*wind,y=s*.25*thrust))
    p.child('Cauda',rot@R(x=.18*math.sin(phase) if clip in ('Idle','Run') else .30*wind-.14*fall,z=.26*breathing))
    for key,offset in LEG_PHASE.items():
        hip,knee,ankle=leg_points(key)
        hip=body+rot@(hip-BODY)
        ank=ankle.copy()
        if run:
            stride=(t+offset)%1
            stance=.49
            if stride<stance:
                ank.y+=-.54+1.08*stride/stance
            else:
                swing=(stride-stance)/(1-stance)
                ank.y+=.54-1.08*ease(swing)
                ank.z+=.46*math.sin(math.pi*swing)**1.3
        if attack and key[0]=='F':
            # Rearing: the forelegs leave the ground, folded, and stamp down
            # again before the charge.
            ank=ank.lerp(body+rot@(ankle-BODY)+V((0,.14,.24)),min(1,wind))
        tucked=ankle+V((.06*(-1 if key[-1]=='L' else 1),.32 if key[0]=='F' else -.29,.43))
        ank=ank.lerp(body+rot@(tucked-BODY),fall)
        pole=rot@V((0,1 if key[0]=='F' else -1,0))
        p.limb('Coxa'+key,'Canela'+key,'Casco'+key,hip,ank,pole,
               R(y=-1.44*fall,x=.23*fall))
    # Author the humanoid in its native rest coordinates, then move that pose onto the saddle.
    sway=.10*math.sin(phase) if run else .025*breathing
    p.torso(lean=.12+sway-.22*wind+.40*thrust+.04*shudder,twist=.15*wind-.30*thrust)
    p.child('Head',R(x=.055+sway*.36-.18*thrust,z=.05*breathing))
    for s,sign in [('L',-1),('R',1)]:
        top=p.child('Thigh.'+s)
        foot=V((sign*.755,.14,.53))
        foot=foot.lerp(V((sign*.43,.05,.25)),rest*.86)
        p.limb('Thigh.'+s,'Shin.'+s,'Foot.'+s,top,foot,(sign*.29,-1,.06),R(x=.13-.18*rest))
    weapon_angle=.76+.09*breathing+(.15*math.sin(phase) if run else 0)-.75*wind+.85*thrust
    weapon_angle=weapon_angle*(1-rest)-.07*rest
    p.arm('L',(-.65,-.48+.36*wind-.42*thrust,1.62+.22*wind-.14*thrust),
          R(x=weapon_angle,y=-.12+.13*rest),(-1,.34,-.42))
    p.arm('R',(.36,-.52,1.47+sway*.14),R(x=-.60),(.85,.32,-.30))
    p.child('Flamula',p.rots['Hand.L']@R(y=.15*math.sin(phase*2) if run else .08*breathing))
    seat=Matrix.Translation(body)@rot.to_4x4()@Matrix.Translation(SEAT-BODY)
    # The rider tumbles off the near side, behind the shoulder, as the mount rolls away.
    slip=Matrix.Translation(V((-1.46,1.40,.56)))@R(x=-1.48,y=-.20,z=-.17).to_4x4()@Matrix.Translation(V((0,0,-1.32)))
    ride=seat.lerp(slip,slide)
    for name in rider_names+['Flamula']:
        p.targets[name]=ride@p.targets[name]
    hand=p.targets['Hand.R'].translation.copy()
    for s in (-1,1):
        name=f'Redea{s}'
        base=p.heads['Focinho']+p.rots['Focinho']@(rig.data.bones[name].head_local-POLL)
        dropped=body+rot@(V((s*.47,-.12,2.13))-BODY)
        end=hand.lerp(dropped,ease((f-10)/10) if dying else 0)
        direction=end-base
        quat=V((0,1,0)).rotation_difference(direction.normalized())
        # Keep the strap's thickness when the hands take up the slack.
        p.place(name,base,quat.to_matrix()@Matrix.Diagonal(V((1,direction.length,1))))
    return p


def floor_z(objects):
    graph=bpy.context.evaluated_depsgraph_get()
    bottom=1e6
    for ob in objects:
        ev=ob.evaluated_get(graph)
        xyz=np.empty(len(ev.data.vertices)*3,dtype=np.float32)
        ev.data.vertices.foreach_get('co',xyz)
        mat=np.asarray(ev.matrix_world)
        bottom=min(bottom,float((xyz.reshape(-1,3)@mat[2,:3]+mat[2,3]).min()))
    return bottom


def animate(scene,rig,rider_names):
    geom=[obj for obj in rig.children_recursive if obj.type=='MESH']
    rider=[obj for obj in geom if not obj.name.startswith('Montaria - ') or any(g.name in rider_names+['Flamula'] for g in obj.vertex_groups)]
    mount=[obj for obj in geom if obj not in rider]
    for clip,last in CLIPS.items():
        marks={'Idle':[], 'Run':[('Apoio dianteiro',1),('Apoio traseiro',13)],
               'Attack':[('Preparar',10),('Impacto',19),('Recuperar',29)],
               'Death':[('Perda de apoio',7),('Impacto',30),('Repouso',45)]}[clip]
        action=bake(scene,rig,clip,last,lambda f:pose_for(rig,rider_names,clip,f),marks)
        action['loop']=clip in ('Idle','Run')
        if clip=='Run':action['stride_height_ratio']=1.08/.49/4.55
        if clip=='Death':
            for f in range(1,last+1):
                scene.frame_set(f)
                for name,objects,settle in [('Javali',mount,ease((f-15)/15)),('Root',rider,ease((f-23)/15))]:
                    z=floor_z(objects)
                    dz=max(0,-z) if z<0 else -z*settle
                    bone=rig.pose.bones[name]
                    bone.location+=bone.bone.matrix_local.to_quaternion().inverted()@V((0,0,dz))
                    bone.keyframe_insert(data_path='location',frame=f,group=name)
            scene.frame_set(last)
            assert abs(floor_z(mount))<.004 and abs(floor_z(rider))<.004
    activate(rig,None)
    for clip,start in [('Idle',1),('Run',68),('Attack',101),('Death',145)]:
        track=rig.animation_data.nla_tracks.new()
        track.name=clip
        strip=track.strips.new(clip,start,bpy.data.actions[clip])
        strip.extrapolation='HOLD_FORWARD'
        scene.timeline_markers.new(clip,frame=start)
    scene.frame_start,scene.frame_end=1,199
    scene.frame_set(1)


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene=bpy.context.scene
    scene.name='Cavaleiro goblin de javali'
    scene.render.fps=30
    rig=import_rider(scene)
    rider_names=list(rig.data.bones.keys())
    add_bones(rig)
    build_mount(scene,rig)
    animate(scene,rig,rider_names)
    scene.world=bpy.data.worlds.new('Luz do bosque')
    scene.world.use_nodes=True
    setup=runpy.run_path(str(HERE/'export_spider.py'))['setup']
    cam=setup(scene,840,24)
    for obj in rig.children_recursive: obj.hide_render=False
    cam.rotation_euler=V((8,3.8,-.65)).to_track_quat('-Z','Y').to_euler()
    center=V((0,-.30,2.25))
    cam.location=center-V((8,3.8,-.65)).normalized()*12
    cam.location+=cam.rotation_euler.to_matrix()@V((-1.15,0,0))
    cam.data.ortho_scale=9.7
    scene.view_settings.exposure=.48
    for area in bpy.context.screen.areas:
        if area.type=='VIEW_3D':
            space=area.spaces.active
            space.shading.color_type='MATERIAL'
            space.overlay.show_overlays=False
            space.region_3d.view_perspective='CAMERA'
    bpy.ops.object.select_all(action='DESELECT')
    OUT.mkdir(parents=True,exist_ok=True)
    bpy.context.preferences.filepaths.save_version=0
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT/'cavaleiro_javali.blend'),compress=True)


if __name__=='__main__':
    main()
