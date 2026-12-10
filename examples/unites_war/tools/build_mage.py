"""Author two standalone static assets. Run with Blender --background --factory-startup."""
import math
import random
import runpy
from pathlib import Path

import bpy
from mathutils import Vector

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / 'assets' / 'mago'
helpers = runpy.run_path(str(HERE / 'build_forest_scene.py'))
Mesh, linear = helpers['Mesh'], helpers['linear']
V = Vector
TAU = math.tau
UP = V((0, 0, 1))


def material(name, rgb, metal=0, rough=.78, glow=0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    rgba = (*map(linear, rgb), 1)
    m.diffuse_color = rgba
    p = m.node_tree.nodes.get('Principled BSDF')
    for key, value in [('Base Color', rgba), ('Metallic', metal), ('Roughness', rough),
                       ('Emission Color', rgba), ('Emission Strength', glow)]:
        p.inputs[key].default_value = value
    return m


def start(name):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.preferences.filepaths.save_version = 0
    s = bpy.context.scene
    s.name = name
    coll = bpy.data.collections.new(name)
    s.collection.children.link(coll)
    coll.asset_mark()
    return coll


def rings(coll, name, rows, mats, smooth=True, index=None, caps=True):
    mesh = Mesh()
    for i, (a, b) in enumerate(zip(rows, rows[1:])):
        for j in range(len(a)):
            k = (j + 1) % len(a)
            mesh.polygon([a[j], a[k], b[k], b[j]], index(i, j) if index else 0)
    if caps:
        mesh.polygon(rows[0][::-1])
        mesh.polygon(rows[-1])
    return mesh.object(name, coll, mats, smooth=smooth)


def loft(coll, name, levels, mat, folds=0, tilt=0, sides=40):
    rows = []
    for i, (x, y, z, w, d) in enumerate(levels):
        row = []
        for j in range(sides):
            a = TAU*j/sides
            wrinkle = 1 + folds*(math.sin(7*a+.4*i) + .45*math.sin(11*a-.5*i))
            row.append((x+w*math.cos(a)*wrinkle, y+d*math.sin(a)*wrinkle, z+tilt*w*math.cos(a)))
        rows.append(row)
    return rings(coll, name, rows, [mat])


def tube(coll, name, points, radii, mat, aspect=1, sides=16):
    pts = [V(p) for p in points]
    rows = []
    for i, (p, radius) in enumerate(zip(pts, radii)):
        axis = (pts[min(i+1,len(pts)-1)]-pts[max(0,i-1)]).normalized()
        u = V((0,-1,0))
        if abs(axis.dot(u)) > .94:
            u = UP
        u = (u-axis*u.dot(axis)).normalized()
        v = axis.cross(u)
        rows.append([p+radius*(u*aspect*math.cos(TAU*j/sides)+v*math.sin(TAU*j/sides)) for j in range(sides)])
    return rings(coll, name, rows, [mat])


def gem(coll, name, center, scales, mat, sub=2):
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=sub, radius=1, location=center)
    ob = bpy.context.object
    for c in list(ob.users_collection):
        c.objects.unlink(ob)
    coll.objects.link(ob)
    ob.name = name
    ob.scale = scales
    ob.data.materials.append(mat)
    return ob


def mage():
    c = start('Mago das Cinzas')
    ash = material('Linho de cinza', (189,184,170))
    pale = material('Marfim gasto', (220,213,191))
    shade = material('Dobras de ardósia', (89,88,84))
    red = material('Carmim lacado', (140,27,38), .25,.39)
    scarlet = material('Seda escarlate', (156,43,47))
    ox = material('Couro vinho', (75,23,31))
    boot = material('Couro carbonizado', (41,39,42))
    black = material('Forro de fuligem', (23,22,28))
    metal = material('Prata envelhecida', (143,149,149), .72,.38)
    brass = material('Latão antigo', (166,123,72), .64,.42)
    wood = material('Freixo pálido', (149,136,118))
    coal = material('Brasa', (253,105,29), .05,.27,1.8)
    # Wide stance, with overlapping boot uppers and a foot-shaped flat sole.
    for side in (-1,1):
        ax, ay = side*.50, side*.075
        loft(c, 'Calças', [(ax,ay,.28,.15,.16),(ax,ay,.60,.16,.16),
             (side*.37,ay-.03,.85,.19,.20),(side*.30,0,1.14,.206,.20),
             (side*.20,0,1.55,.23,.22)],boot,.028)
        for name, levels, m in [
            ('Sola',[(.033,.18,.286),(.068,.19,.30),(.096,.185,.29)],black),
            ('Bota',[(.08,.184,.285),(.14,.188,.276),(.215,.162,.228),(.27,.142,.16)],boot)]:
            loft(c,name,[(ax+side*.045,ay-.125,z,w,d) for z,w,d in levels],m)
        loft(c,'Cano da bota',[(ax,ay,.15,.14,.16),(ax,ay,.38,.16,.15),
             (side*.435,ay,.58,.18,.175),(side*.41,ay,.68,.19,.17)],boot, .022)
        for z,x in [(.34,ax),(.60,side*.43)]:
            loft(c,'Correia da bota',[(x,ay,z,.178,.173),(x,ay,z+.047,.181,.176)],ox)
            gem(c,'Rebite da bota',(x+side*.095,ay-.15,z+.025),(.022,.014,.022),brass,1)
    loft(c,'Gibão',[(0,0,1.10,.38,.24),(0,0,1.48,.36,.24),(0,0,1.72,.32,.22),
        (0,0,2.04,.44,.265),(0,0,2.19,.48,.25),(0,0,2.30,.26,.19)],shade,.026)
    # Continuous mantle across the back with open front and two long hanging corners.
    rows=[]
    for t in (0,.12,.28,.49,.72,.947,.967,1):
        row=[]
        for j in range(49):
            a=math.radians(-46+274*j/48)
            ripple=math.cos(a*10+.8*t)
            x=(.40+.27*t)*math.cos(a)+.19*t*t
            y=(.25+.12*t)*math.sin(a)+.13*t+.046*t*ripple
            z=2.32-2.06*t+.105*t*math.cos(a*3)+.04*t*ripple
            row.append(V((x,y,z)))
        rows.append(row)
    def panel(name, rows, materials, color):
        mesh=Mesh()
        for i,(a,b) in enumerate(zip(rows,rows[1:])):
            for j in range(len(a)-1):
                mesh.polygon([a[j],a[j+1],b[j+1],b[j]],color(i,j))
        ob=mesh.object(name,c,materials,smooth=True)
        ob.modifiers.new('Espessura do pano','SOLIDIFY').thickness=.019
        return ob
    panel('Manto aberto de duas pontas',rows,[ash,shade,brass],lambda i,j: 2 if i==5 else 1 if j in (1,46) else 0)
    # Split, tapered front panels with woven borders and a double hem stripe.
    for side in (-1,1):
        rows=[]
        for t in (0,.16,.36,.60,.80,.88,.91,.96,1):
            row=[]
            for j in range(13):
                u=j/12
                x=side*(.015+.30*u+.12*t+.055*t*math.sin(math.pi*u))
                y=-.237-.08*t-.025*math.sin(math.pi*u*2)
                z=1.70-t*(.67+.24*(1-u)) + .025*u
                row.append(V((x,y,z)))
            rows.append(row)
        panel('Escapulário fendido',rows,[pale,shade,red],lambda i,j: 2 if i==5 else 1 if j==10 else 0)
    for z,w,d,h,m in [(1.63,.382,.252,.16,ox),(1.68,.392,.26,.05,scarlet)]:
        loft(c,'Faixa de cintura',[(0,0,z,w,d),(0,0,z+h,w,d)],m,.009)
    gem(c,'Fivela de losango',(0,-.28,1.71),(.09,.035,.09),brass,1)
    for idx,(z,w,d) in enumerate([(2.19,.515,.302),(2.30,.40,.275),(2.39,.305,.235)]):
        loft(c,'Gola de linho',[(0,0,z-.10,w,d),(0,0,z-.065,w*1.02,d*1.02),
             (0,0,z+.095,w*.57,d*.78)],pale if idx==2 else ash,.028,.09)
    # A split-flame brooch identifies the caster even with the staff removed.
    badge=Mesh()
    def badge_face(points,y,mat):
        badge.polygon([(x-.045,y,z) for x,z in points],mat)
    badge_face([(-.108,2.15),(0,2.245),(.108,2.15),(.077,2.012),(0,1.953),(-.077,2.012)],-.307,0)
    badge_face([(-.078,2.15),(0,2.212),(.078,2.15),(.054,2.026),(0,1.984),(-.054,2.026)],-.312,1)
    badge_face([(-.045,2.05),(-.036,2.11),(-.009,2.08),(.019,2.174),(.052,2.106),(.04,2.043),(0,2.014)],-.317,2)
    badge.object('Broche da chama partida',c,[brass,ox,pale])
    for s in (-1,1):
        tube(c,'Cordão de prata',[(s*.34,-.192,2.19),(s*.235,-.269,2.115),(-.045+s*.088,-.302,2.12)],
             [.014,.014,.014],metal,sides=8)
    # Hood opening faces left of camera. The upper lip overhangs the recessed mask.
    f=V((-.55,-.835,0)).normalized()
    side=V((-f.y,f.x,0))
    hc=V((-.07,-.012,2.76))
    rows=[]
    profiles=[(.28,.287,.337),(.217,.36,.39),(.055,.407,.415),(-.13,.392,.40),
              (-.27,.33,.35),(-.36,.23,.27),(-.405,.115,.15),(-.422,.025,.045)]
    for i,(depth,w,h) in enumerate(profiles):
        row=[]
        for j in range(48):
            a=TAU*j/48
            height=math.sin(a)
            brow=max(0,height)**1.5
            ruffle=.009*math.sin(6*a+i*.63)
            row.append(hc + f*(depth+(.14 if i<2 else .03)*brow)
                       +side*((w+ruffle)*math.cos(a)) + UP*((h+ruffle)*height-.08*brow*(i==0)))
        rows.append(row)
    hood=rings(c,'Capuz de cinzas',rows,[ash,pale],index=lambda i,j: int(i==0),caps=False)
    hood.data.flip_normals()
    hood.data.materials.append(black)
    mod=hood.modifiers.new('Forro escuro','SOLIDIFY')
    mod.thickness=.022
    mod.material_offset=2
    tube(c,'Vivo do capuz',rows[0]+[rows[0][0]],[.013]*49,shade,sides=8)
    for a in (6,16,28):
        tube(c,'Costura dos painéis',[r[a]+(r[a]-hc).normalized()*.009 for r in rows[:-1]],[.006]*7,pale,sides=6)
    gem(c,'Máscara sob o capuz',hc+f*.065,(.235,.204,.28),black,3)
    # Ruby face veil and two narrow, warm eye slits under the brim.
    rows=[]
    for z,w,depth in [(-.26,.15,.22),(-.18,.225,.25),(-.09,.265,.285),(-.037,.265,.296)]:
        rows.append([hc+side*(w*math.sin(a))+f*(depth*math.cos(a)+.036)+UP*(z+.032*math.cos(a))
                     for a in [TAU*j/32 for j in range(32)]])
    rings(c,'Véu de granada',rows,[red,ox],index=lambda i,j:int(i==1))
    for s in (-1,1):
        p=hc+f*.287+side*(s*.104)+UP*.062
        tube(c,'Olhar de brasa',[p-side*s*.055-UP*.009,p,p+side*s*.051+UP*.013],[.002,.014,.002],coal,sides=8)
    # Sloping staff centered in both fists. Everything on the staff shares one parent.
    axis=V((1,0,-.213)).normalized()
    center=V((-.06,-.545,1.51))
    staff=bpy.data.objects.new('Bastão de cinzas',None)
    c.objects.link(staff)
    def bar(name,a,b,r1,r2,m):
        ob=tube(c,name,[center+a*axis,center+b*axis],[r1,r2],m,sides=12)
        ob.parent=staff
    bar('Haste de freixo',-2.10,2.12,.059,.067,wood)
    for a,b,r,m in [(-2.14,-1.98,.072,metal),(-2.17,-2.13,.058,brass),
                    (1.97,2.15,.079,metal),(-.89,.33,.067,ox)]:
        bar('Guarnição do bastão',a,b,r,r,m)
    for a in (-2.0,-1.94,-.91,-.86,.31,.36,1.93,2.09):
        bar('Anel gravado',a,a+.026,.076,.076,brass)
    jewel=gem(c,'Brasa selada',center-axis*2.16,(.062,.057,.057),coal)
    jewel.parent=staff
    for s,at in [(-1,-.71),(1,.14)]:
        hand=center+axis*at
        shoulder=V((s*.40,0,2.16))
        elbow=V((-.65 if s<0 else .59,-.19,1.86 if s<0 else 1.89))
        wrist=hand+V((.075,.09,.105))
        tube(c,'Manga rubra',[shoulder,shoulder.lerp(elbow,.50),elbow,wrist],[.204,.183,.13,.092],scarlet)
        sx,sy,sz=shoulder
        for dz,width,depth,height,finish in [(-.042,.252,.248,.10,ox),(.015,.267,.26,.178,red)]:
            loft(c,'Espaldeira de granada',[(sx,sy,sz+dz,width*.96,depth*.97),
                 (sx,sy,sz+dz+.024,width,depth),(sx,sy,sz+dz+height*.64,width*.84,depth*.86),
                 (sx,sy,sz+dz+height,width*.38,depth*.37)],finish,.012,-s*.32,28)
        for dx in (-.09,.09):
            gem(c,'Cravo de latão',(sx+dx,sy-.228,sz+.048-s*.32*dx),(.021,.012,.021),brass)
        tube(c,'Punho de linho',[elbow,elbow.lerp(wrist,.30),wrist],[.155,.162,.118],ash)
        tube(c,'Orla do punho',[wrist.lerp(elbow,.14),wrist],[.125,.123],brass)
        gem(c,'Luva de couro',hand+V((.012,.030,.049)),(.135,.103,.124),ox)
        for j in range(4):
            base=hand+axis*((j-1.5)*.049)
            tube(c,'Dedos sobre a empunhadura',[base+V((0,.048,.085)),base+V((0,-.035,.091)),
                 base+V((0,-.088,.035)),base+V((0,-.072,-.036))],[.032,.035,.034,.025],red,sides=10)
        p=hand+axis*s*.10
        tube(c,'Polegar',[p+V((0,.06,.043)),p+V((0,.055,-.046)),p+V((0,-.012,-.073))],
             [.048,.045,.03],ox)
    return c


def flame_material(name, hot, mid, tip, power):
    m=material(name,mid,glow=power)
    nodes=m.node_tree.nodes
    links=m.node_tree.links
    img=bpy.data.images.new(name+' - veios de chama',192,64,alpha=False)
    pixels=[]
    for y in range(64):
        angle=TAU*y/63
        for x in range(192):
            t=x/191
            # Elongated hot filaments curl around the volume as it cools.
            wave=math.sin(3*angle+5.4*t+1.45*math.sin(2*angle-9*t))
            fine=math.sin(6*angle-8*t+1.2*math.sin(13*t+angle))
            v=max(0,min(1,.16+.78*t+.28*wave+.13*fine))
            a,b=(hot,mid) if v<.52 else (mid,tip)
            w=v/.52 if v<.52 else (v-.52)/.48
            pixels.extend([*((a[i]*(1-w)+b[i]*w)/255 for i in range(3)),1])
    img.pixels[:]=pixels
    img.pack()
    tex=nodes.new('ShaderNodeTexImage')
    tex.image=img
    tex.extension='EXTEND'
    shader=nodes.get('Principled BSDF')
    for key in ['Base Color','Emission Color']:
        links.new(tex.outputs['Color'],shader.inputs[key])
    return m


def fireball():
    c=start('Projétil de fogo')
    gold=flame_material('Núcleo solar',(255,245,173),(255,183,41),(249,79,8),3.3)
    flame=flame_material('Chama de açafrão',(255,189,42),(255,103,9),(190,23,5),2.2)
    red=flame_material('Língua de carmim',(255,111,10),(235,53,6),(142,16,8),1.4)
    sparks=material('Faíscas incandescentes',(255,155,36),glow=3.8)
    # Leading cap at -X. Trails fork and curl at different depths around the core.
    for n,(start_x,length,radius,offset,angle,m) in enumerate([
        (-.63,2.01,.48,0,0,flame),(-.52,2.02,.255,.235,1.05,gold),
        (-.49,2.04,.221,.28,3.8,gold),(-.38,2.81,.165,.28,2.6,red),
        (-.46,2.30,.182,.26,5.30,red),(-.39,2.06,.12,.34,.35,flame),
        (-.52,1.81,.115,.27,4.72,flame)]):
        rows=[]
        for i in range(27):
            t=i/26
            cross=radius*(max(.0001,math.sin(math.pi*t**.57))**.62)*(1-.90*t)
            phase=angle+1.83*t+.39*math.sin(TAU*t+.7*n)
            dist=offset*(.12+1.30*math.sin(math.pi*t*.84))
            y=dist*math.cos(phase)+.11*t*math.sin(TAU*t+n)
            z=dist*math.sin(phase)+.23*t*math.sin(TAU*t*1.19+n)
            row=[]
            for j in range(16):
                a=TAU*j/16
                r=cross*(1+.13*math.sin(3*a+6*t+n)+.06*math.sin(5*a-8*t))
                row.append((start_x+length*t,y+r*math.cos(a),z+r*math.sin(a)*(.68 if n else 1)))
            rows.append(row)
        ob=rings(c,'Coração da chama' if n==0 else f'Língua de fogo {n}',rows,[m])
        uv=ob.data.uv_layers.new(name='Cor ao longo da chama')
        for poly in ob.data.polygons:
            angles=[]
            for vi in poly.vertices:
                co=ob.data.vertices[vi].co
                t=(co.x-start_x)/length
                ring=min(26,max(0,round(t*26)))
                j=min(range(16),key=lambda k:(co-V(rows[ring][k])).length_squared)
                angles.append(j/16)
            for li,v in zip(poly.loop_indices,angles):
                co=ob.data.vertices[ob.data.loops[li].vertex_index].co
                if max(angles)-min(angles)>.5 and v<.5:
                    v+=1
                uv.data[li].uv=((co.x-start_x)/length,v)
    rng=random.Random(47)
    for i in range(29):
        x=rng.uniform(-.36,2.55)
        a=rng.uniform(0,TAU)
        d=rng.uniform(.34,.57)*(1+.09*x)
        r=rng.uniform(.008,.021)
        ob=gem(c,'Centelha', (x,d*math.cos(a),d*math.sin(a)),(r*rng.uniform(1.6,4),r*.68,r),sparks,1)
        ob.rotation_euler.y=rng.uniform(-.3,.3)
    return c


def publish(c,stem,target,offset,scale,dimensions):
    scene=bpy.context.scene
    bpy.ops.object.select_all(action='DESELECT')
    for ob in c.objects:
        ob.select_set(True)
    bpy.context.view_layer.objects.active=next(ob for ob in c.objects if ob.type=='MESH')
    bpy.ops.export_scene.gltf(filepath=str(OUT/(stem+'.glb')),use_selection=True,export_animations=False,
                              export_cameras=False,export_lights=False)
    studio=bpy.data.collections.new('Estúdio de prévia')
    scene.collection.children.link(studio)
    target=V(target)
    camera=bpy.data.objects.new('Câmera de apresentação',bpy.data.cameras.new('Retrato'))
    studio.objects.link(camera)
    camera.location=target+V(offset)
    camera.rotation_euler=(target-camera.location).to_track_quat('-Z','Y').to_euler()
    camera.data.type='ORTHO'
    camera.data.ortho_scale=scale
    scene.camera=camera
    scene.world=bpy.data.worlds.new('Noite de ardósia')
    scene.world.color=(.22,.22,.25) if stem=='mago' else (.006,.008,.012)
    for loc,energy,size,color in [((-3,-4,6),480,4,(1,.84,.67)),((4,-2,4),280,3,(.65,.78,1)),
                                   ((2,3,5),740,2.6,(.91,.76,.61))]:
        data=bpy.data.lights.new('Luz de estúdio','AREA')
        ob=bpy.data.objects.new(data.name,data)
        studio.objects.link(ob)
        ob.location=loc
        ob.rotation_euler=(target-ob.location).to_track_quat('-Z','Y').to_euler()
        data.energy,data.size,data.color=energy*(.025 if stem=='fogo' else 1),size,color
    floor=Mesh()
    floor.box((0,0,-.037 if stem=='mago' else -.91),(200,200,.14 if stem=='mago' else .12))
    floor.object('Fundo do estúdio',studio,[material('Ardósia fosca',(52,58,65) if stem=='mago' else (21,24,32))])
    scene.render.engine='CYCLES'
    scene.cycles.samples=24
    scene.cycles.use_denoising=True
    scene.render.resolution_x,scene.render.resolution_y=dimensions
    scene.render.resolution_percentage=100
    if stem=='fogo':
        scene.view_settings.view_transform='Standard'
        scene.view_settings.exposure=-.45
        tree=bpy.data.node_groups.new('Halo das brasas','CompositorNodeTree')
        scene.compositing_node_group=tree
        tree.interface.new_socket(name='Image',in_out='OUTPUT',socket_type='NodeSocketColor')
        src=tree.nodes.new('CompositorNodeRLayers')
        glow=tree.nodes.new('CompositorNodeGlare')
        glow.inputs['Type'].default_value='Fog Glow'
        glow.inputs['Quality'].default_value='High'
        glow.inputs['Strength'].default_value=.8
        tree.links.new(src.outputs['Image'],glow.inputs['Image'])
        tree.links.new(glow.outputs['Image'],tree.nodes.new('NodeGroupOutput').inputs[0])
    bpy.ops.object.select_all(action='DESELECT')
    for area in bpy.context.screen.areas:
        if area.type=='VIEW_3D':
            view=area.spaces.active
            view.region_3d.view_perspective='CAMERA'
            view.region_3d.view_camera_zoom=12
            view.region_3d.view_location=target
            view.shading.color_type='MATERIAL'
            view.overlay.show_overlays=False
    scene.render.filepath='//'+stem+'.png'
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT/(stem+'.blend')),compress=True)
    bpy.ops.render.render(write_still=True)


if __name__=='__main__':
    OUT.mkdir(parents=True,exist_ok=True)
    publish(mage(),'mago',(0,0,1.64),(-1.15,-9,2.14),4.96,(930,805))
    publish(fireball(),'fogo',(.93,0,.01),(-.8,-8,2.0),3.82,(900,452))
