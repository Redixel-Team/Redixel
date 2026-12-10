"""Dress the saved river valley and export an editable woodland scene."""
import math
import random
import re
import runpy
from pathlib import Path

import bpy
from mathutils import Vector

HERE=Path(__file__).resolve().parent
H=runpy.run_path(str(HERE/'build_forest_scene.py'))
Mesh,linear=H['Mesh'],H['linear']
V=Vector
TAU=math.tau
rng=random.Random(39187)


def surface(name, rgb):
    mat=bpy.data.materials.new(name)
    rgba=(*[linear(c) for c in rgb],1)
    mat.diffuse_color=rgba
    mat.use_nodes=True
    bsdf=mat.node_tree.nodes['Principled BSDF']
    bsdf.inputs['Base Color'].default_value=rgba
    bsdf.inputs['Roughness'].default_value=.88
    return mat


def blob(mesh, center, radii, index, phase, sides=9):
    # Uneven, staggered rings give each spray a broken foliage silhouette.
    rows=[]
    for k,(z,r) in enumerate([(-.92,.37),(-.42,.91),(.18,1),(.68,.71),(.96,.23)]):
        ring=[]
        for j in range(sides):
            a=TAU*(j+.33*(k%2))/sides+phase
            n=1+.13*math.sin(3*a+phase+k*.65)+.07*math.sin(5*a-k)
            ring.append(center+V((radii[0]*r*n*math.cos(a),radii[1]*r*n*math.sin(a),
                                   radii[2]*(z+.105*math.sin(3*a+phase)))))
        rows.append(ring)
    mesh.polygon(rows[0][::-1],index)
    for k,(a,b) in enumerate(zip(rows,rows[1:])):
        for j in range(sides):
            n=(j+1)%sides
            mesh.polygon([a[j],a[n],b[n],b[j]],index)
    mesh.polygon(rows[-1],index)


def pine(leaves, foot, h, radius, base_index, phase):
    for k in range(4):
        z=h*(.30+.165*k)
        r=radius*(1-.20*k)
        rings=[]
        for zz,rr in [(0,.76),(.08,1),(.29,.62),(.70,.04)]:
            row=[]
            for j in range(16):
                a=TAU*j/16+phase+.28*k
                twig=(1 if j%2 else .76)*(1+.12*math.sin(a*3+k))
                row.append(foot+V((r*rr*twig*math.cos(a),r*rr*.8*twig*math.sin(a),
                                   z+h*(zz*.35-.052*(j%2)*rr))))
            rings.append(row)
        leaves.polygon(rings[0][::-1],base_index)
        for i,(a,b) in enumerate(zip(rings,rings[1:])):
            for j in range(16):
                n=(j+1)%16
                leaves.polygon([a[j],a[n],b[n],b[j]],base_index+(i>0)+(i==2 and k>1))


def deciduous(wood,leaves,base,h,r,kind,phase):
    birch=kind=='birch'
    bark=1 if birch else 0
    def p(x,y,z):
        return base+V((x*r,y*r,z*h))
    bend=rng.uniform(-.17,.17)
    low,mid,top=p(.03,0,.24),p(bend,.035,.52),p(bend+.06,0,.84)
    thick=h*(.027 if birch else .043)
    wood.branch(base,low,thick*1.34,thick,bark)
    wood.branch(low,mid,thick,thick*.74,bark)
    wood.branch(mid,top,thick*.74,thick*.20,bark)
    for j in range(4):
        a=phase+j*TAU/4
        wood.branch(base+V((0,0,thick)),p(.33*math.cos(a),.32*math.sin(a),.002),
                    thick*.71,thick*.09,bark)
    if birch:
        for j in range(7):
            z=.09+j*.065
            a=-2.4+.50*math.sin(phase+j*2.2)
            c=base.lerp(low,z/.24) if z<.24 else low.lerp(mid,(z-.24)/.28)
            wide=thick*(1.12-z*.65)
            left=c+V((math.cos(a)*wide,math.sin(a)*wide,0))
            front=c+V((math.cos(a+.65)*wide,math.sin(a+.65)*wide,.009*h))
            right=c+V((math.cos(a+1.4)*wide,math.sin(a+1.4)*wide,.006*h))
            wood.polygon([left,front,right,front+V((0,0,.009*h))],2)
    for j in range(6):
        a=phase+j*2.4
        reach=(.88 if j<3 else .54)*rng.uniform(.85,1.1)
        z=(.62+j*.051)+rng.uniform(-.035,.035)
        end=p(math.cos(a)*reach+bend,math.sin(a)*reach*.68,z)
        start=low.lerp(mid,.34+j*.09) if j<4 else mid
        elbow=start.lerp(end,.60)-V((0,0,h*.06))
        wood.branch(start,elbow,thick*.63,thick*.39,bark)
        wood.branch(elbow,end,thick*.39,thick*.13,bark)
        rad=r*rng.uniform(.46,.58)
        color=(3 if birch else 0)+(j%3)
        blob(leaves,end,(rad,rad*.88,rad*(1.16 if birch else .82)),color,a)
        for k in range(3):
            theta=a+k*TAU/3
            sprig=end+V((math.cos(theta)*rad*.63,math.sin(theta)*rad*.6,
                         rad*(.06+.19*k)))
            blob(leaves,sprig,(rad*.51,rad*.48,rad*.43),color,theta,7)
    blob(leaves,top+V((0,0,r*.18)),(r*.59,r*.48,r*.57),5 if birch else 2,phase)


def fern(mesh,base,size,phase):
    for k in range(7):
        a=phase+k*TAU/7
        reach=V((math.cos(a),math.sin(a),0))*size
        side=V((-math.sin(a),math.cos(a),0))*size
        def stem(t):
            return base+reach*t+V((0,0,size*(1.65*t-.95*t*t)))
        for j in range(1,6):
            t=j/7
            c=stem(t)
            for sign in (-1,1):
                mid=c+reach*.095+side*sign*.095
                tip=c+reach*.23+side*sign*(.19*math.sin(t*math.pi)+.035)
                mesh.polygon([c,mid+V((0,0,size*.06)),tip,stem(t+.105)],k%2)
        mesh.polygon([stem(.67),stem(.79)+side*.055,stem(1),stem(.79)-side*.055],1)


def main():
    scene=bpy.context.scene
    col=bpy.data.collections.new('Bosque - árvores, clareiras e acampamentos')
    scene.collection.children.link(col)
    graph=bpy.context.evaluated_depsgraph_get()
    terrain=[obj.evaluated_get(graph) for obj in scene.objects if obj.name.startswith(
        ('Colina ','Rio - encostas','Floresta - solo','Terreno - barranco','Terreno - caminho','Terreno - borda de grama'))]
    def ground(x,d):
        hits=[]
        for ob in terrain:
            inv=ob.matrix_world.inverted_safe()
            hit,pt,_,_=ob.ray_cast(inv@V((x,d,30)),inv.to_3x3()@V((0,0,-1)))
            if hit:
                hits.append((ob.matrix_world@pt).z)
        return V((x,d,max(hits))) if hits else None

    wood,leaves,under,stone,camp=Mesh(),Mesh(),Mesh(),Mesh(),Mesh()
    bark=[surface('Bosque - '+n,c) for n,c in [('casca',(85,71,48)),('bétula',(191,187,151)),
              ('cicatriz da casca',(77,77,61)),('lenho cortado',(174,132,79))]]
    foliage=[surface('Bosque - '+n,c) for n,c in [
        ('carvalho sombreado',(70,104,59)),('carvalho',(88,127,66)),('carvalho ao sol',(112,143,72)),
        ('folha de bétula',(102,137,73)),('bétula ao sol',(126,153,78)),('folha nova',(149,163,83)),
        ('agulhas em sombra',(55,92,77)),('agulhas verdes',(65,108,84)),('ponteiros de pinheiro',(91,130,92)),
        ('mata distante',(111,145,111)),('mata distante clara',(119,151,116)),('mata no horizonte',(128,154,119))]]
    flora=[surface('Bosque - '+n,c) for n,c in [('samambaia',(59,105,52)),('broto',(108,147,64)),
        ('gramínea',(141,151,68)),('flor creme',(218,194,125)),('flor ocre',(199,145,72))]]
    rockm=[surface('Bosque - '+n,c) for n,c in [('xisto',(112,119,99)),('pedra ao sol',(146,144,117)),
                                                  ('musgo',(115,139,73))]]
    tree_ids=sorted({int(m[1]) for ob in scene.objects if (m:=re.match(r'Arvore (\d+) - tronco',ob.name))})
    for i in tree_ids:
        trunk=scene.objects[f'Arvore {i:02} - tronco e galhos']
        center=scene.objects[f'Arvore {i:02} - copa 1']
        scale=center.scale.x*40/24
        x=center.location.x+24*scale/40
        d=center.location.y
        base=ground(x,d)
        if base is None:
            continue
        for ob in tuple(trunk.users_collection[0].objects):
            if ob.name.startswith(f'Arvore {i:02} - '):
                ob.hide_render=True
                ob.hide_set(True)
        h=3.12*scale*rng.uniform(.90,1.12)
        r=1.09*scale
        kind=('oak','pine','birch','oak','birch','pine','oak')[i%7]
        if kind=='pine':
            wood.branch(base,base+V((.025,0,h*.94)),h*.037,h*.012,0)
            pine(leaves,base,h,r,6,i*.83)
        else:
            deciduous(wood,leaves,base,h,r*(.84 if kind=='birch' else 1.12),kind,i*.83)

    # Small stands in the middle distance leave the skyline and the river mouth open.
    for center in (7.8,19.2,37.6,50.5,56.2):
        for j in range(7):
            x=center+j*.58+rng.uniform(-.15,.15)
            base=ground(x,12.8+rng.uniform(-.4,.4))
            if base is not None:
                h=rng.uniform(.72,1.26)
                wood.branch(base,base+V((0,0,h*.88)),.025,.009)
                pine(leaves,base,h,h*.30,9,j)

    for i in range(92):
        x=i*.65+rng.uniform(-.23,.23)
        if 27.1<x<33.45 or x<0 or x>60:
            continue
        base=ground(x,rng.uniform(3.0,6.8))
        if base is None:
            continue
        if i%6==0:
            for k in range(4):
                c=ground(x+.12*k,base.y+.04*math.sin(k))
                s=rng.uniform(.10,.24)
                if c is not None:
                    blob(stone,c+V((0,0,.025)),(s*1.3,s*.85,s*.63),k%2,i+k,7)
                    if k==0:
                        blob(stone,c+V((-.02,0,s*.41)),(s*.85,s*.65,s*.23),2,i,7)
        elif i%3==0:
            for k in range(3):
                c=ground(x+.17*k,base.y+.06*k)
                if c is not None:
                    s=rng.uniform(.16,.34)
                    blob(leaves,c+V((0,0,s*.41)),(s,s*.8,s*.66),k%3,i+k,8)
        else:
            fern(under,base,rng.uniform(.12,.30),i)
        for k in range(7):
            c=ground(x+rng.uniform(-.23,.23),base.y+rng.uniform(-.12,.12))
            if c is None:
                continue
            h=rng.uniform(.06,.16)
            tip=c+V((rng.uniform(-.065,.065),0,h))
            under.polygon([c-V((.018,0,0)),c+V((.016,0,0)),tip],1+k%2)
            if i%7 in (0,1) and k%2==0:
                blob(under,tip,(.031,.023,.022),3+i%2,k,6)

    # Small canvas shelters, split logs and a pair of simple palisades by the keeps.
    tentm=[surface('Acampamento - '+n,c) for n,c in [('lona verde',(118,126,81)),
        ('lona vinho',(139,91,69)),('barra de lona',(163,137,89))]]
    for n,x in enumerate((4.05,55.9)):
        d=4.15
        c=ground(x,d)
        if c is None:
            continue
        def p(dx,dy,z):
            # Turn the ridge so the open gable reads in side view.
            return c+V((.69*dx-.72*dy,.72*dx+.69*dy,z))
        for sign in (-1,1):
            roof=[p(-.58,-.03,.59),p(.59,.04,.68),p(.67,sign*.54,.085),p(-.67,sign*.50,.09)]
            camp.polygon(roof,n)
            camp.polygon([roof[2],roof[3],roof[3]+V((0,0,-.046)),roof[2]+V((0,0,-.046))],2)
        camp.polygon([p(-.59,-.48,.10),p(-.59,0,.60),p(-.61,-.14,.28),p(-.68,-.31,.12)],2)
        for dy in (-.49,.49):
            peg=ground(p(-.87,dy*1.35,0).x,p(-.87,dy*1.35,0).y)
            if peg is not None:
                wood.branch(p(-.61,dy,.15),peg+V((0,0,.045)),.014,.010,3,5)
                wood.branch(peg,peg+V((.018,0,.09)),.018,.013,0,6)
        for dx in (-.56,.56):
            for dy in (-.29,.29):
                wood.branch(p(dx,dy,0),p(dx,0,.73),.034,.022)
        for k in range(5):
            start=p(.86+(k%3)*.096,-.12,.068+.095*(k//3))
            end=start+V((.09,.47,.015))
            wood.branch(start,end,.062,.057)
            wood.branch(start-V((.001,.008,.001)),start,.049,.050,3)
        for j in range(5):
            q=ground(x-1.5-.28*j,d+.1)
            if q is not None:
                wood.branch(q,q+V((.025,0,.23+.035*(j%3))),.043,.034)
                if j:
                    wood.branch(last+V((0,0,.15)),q+V((0,0,.15)),.032,.029)
                last=q

    # Roots revealed in local cuts along the turf give the near bank depth.
    earth=Mesh()
    for i in range(21):
        x=1.1+i*2.83+rng.uniform(-.65,.65)
        d=-1.55
        base=H['point'](x*40,H['ground'](x*40)+5,d)
        axis=rng.choice((-1,1))
        for finger in range(rng.randint(2,4)):
            p=base+V((rng.uniform(-.10,.10),0,0))
            reach=rng.uniform(.30,.94)*axis
            drop=rng.uniform(.22,.66)
            elbow=p+V((reach*.39,0,-drop*.24))
            knot=p+V((reach*.66,0,-drop*.74))
            end=p+V((reach,0,-drop))
            for a,b,ra,rb in [(p,elbow,.041,.031),(elbow,knot,.031,.018),(knot,end,.018,.004)]:
                earth.branch(a,b,ra,rb,0,6)
            earth.branch(knot,knot+V((-.10*axis,-.002,-.13)),.015,.003,0,5)
    earth.object('Bosque - raízes expostas no barranco',col,[surface('Raízes de terra',(105,89,59))])
    wood.object('Bosque - troncos, raízes e madeira cortada',col,bark)
    canopy=leaves.object('Bosque - copas e moitas',col,foliage)
    for face in canopy.data.polygons:
        face.use_smooth=face.material_index<6
    stone.object('Bosque - rochas cobertas de musgo',col,rockm)
    under.object('Bosque - samambaias e flores silvestres',col,flora)
    camp.object('Bosque - abrigos de campanha',col,tentm)
    scene.camera=scene.objects['Camera - Vale e rio']
    bpy.context.preferences.filepaths.save_version=0
    bpy.ops.wm.save_as_mainfile(filepath=str(Path(bpy.data.filepath).with_name('bosque_de_campanha.blend')),compress=True)


if __name__=='__main__':
    main()
