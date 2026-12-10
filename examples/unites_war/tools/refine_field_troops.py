"""Detail the saved raider or troop lineup, retaining its rest space, weights and clips."""
import math
import runpy
from pathlib import Path

import bpy
from mathutils import Vector

HERE = Path(__file__).resolve().parent
H = runpy.run_path(str(HERE / 'build_goblin_units.py'))
Mesh, Parts, material = H['Mesh'], H['Parts'], H['material']
TAU = math.tau


def shell(parts, name, bone, rings, mats, segments=16):
    """Build overlapping armour lames or a cloth cowl from offset elliptical profiles."""
    mesh = Mesh()
    rows = []
    for cx, cy, z, rx, ry, scallop in rings:
        row = []
        for i in range(segments):
            a = TAU*i/segments
            row.append((cx+rx*math.cos(a), cy+ry*math.sin(a), z+scallop*(i % 2)))
        rows.append(row)
    for k, (first, second) in enumerate(zip(rows,rows[1:])):
        for i in range(segments):
            j=(i+1)%segments
            mesh.polygon([first[i],second[i],second[j],first[j]], min(k,len(mats)-1))
    obj=parts.obj(mesh,name,mats,bone)
    obj.modifiers.new('Espessura','SOLIDIFY').thickness=.014
    return obj


def badge(parts, name, bone, outline, ridge, mats):
    mesh=Mesh()
    for i,pt in enumerate(outline):
        mesh.polygon([pt,outline[(i+1)%len(outline)],ridge], int(i>=len(outline)//2))
    return parts.obj(mesh,name,mats,bone)


def detail_unit(scene, root, role, palette):
    rig=next(o for o in root.children_recursive if o.type=='ARMATURE')
    parts=Parts(role+' de campanha',scene,root,rig)
    brass, light, steel, edge, moss, leaf, oxblood, ivory=palette
    if role=='Ogro':
        body=next(o for o in root.children_recursive if 'Anatomia macica' in o.name)
        # Sculpt the deltoids, upper arms and chest in the existing weighted mesh.
        for v in body.data.vertices:
            x,y,z=v.co
            mass=math.exp(-((abs(x)-1.12)/.53)**2-((z-3.35)/.58)**2)
            v.co.x+=math.copysign(.115*mass,x)
            if y<0:
                v.co.y-=.095*math.exp(-((abs(x)-.43)/.38)**2-((z-3.22)/.33)**2)
        for j,(z,width) in enumerate([(3.61,.54),(3.40,.49),(3.17,.43)]):
            cx=-1.1-.14*j
            shell(parts,'Lâmina do espaldar '+str(j+1),'UpperArm.L',
                  [(cx,.02,z+.10,width*.78,.35,0),(cx,.02,z,width,.48,0),
                   (cx,.02,z-.11,width*.97,.46,-.028),(cx,.02,z-.15,width*.96,.45,-.028)],
                  [steel,steel,brass])
            parts.oval('Rebite largo '+str(j),(cx-.04,-.455,z-.045),(.064,.035,.064),light,'UpperArm.L')
        # Trophies hang from a short, visible leather cord across the chest.
        cord=[(-.76,-.42,3.64),(-.51,-.60,3.45),(-.21,-.66,3.40),(.12,-.65,3.45),(.41,-.56,3.58)]
        parts.line('Gargantilha',cord,.043,oxblood,'Chest')
        for i,(x,y,z) in enumerate(cord[1:-1]):
            parts.spike('Dente de troféu '+str(i),(x,y-.035,z),(x-.04,y-.08,z-.27-.07*(i==1)),.08,ivory,'Chest')
        # Forged flanges turn the club's round head into a battered timber maul.
        for i in range(6):
            a=TAU*i/6
            u=Vector((math.cos(a),math.sin(a),0))
            side=Vector((-u.y,u.x,0))
            hub=Vector((2.04,-.35,3.15))
            def lug(rad,offset,z):
                return hub+u*rad+side*offset+Vector((0,0,z))
            badge(parts,'Aleta do malho '+str(i),'Hand.R',
                  [lug(.29,-.095,-.40),lug(.30,-.10,.40),lug(.32,.10,.34),lug(.32,.12,-.39)],
                  lug(.51,0,.19),[steel,edge])
        for side in (-1,1):
            jaw=[(side*.31,-.70,3.92),(side*.40,-.78,4.02),(side*.45,-.77,4.19),(side*.46,-.74,4.32)]
            fang=Mesh()
            for a,b,r1,r2 in zip(jaw,jaw[1:],[.085,.067,.036],[.067,.036,.004]):
                fang.branch(a,b,r1,r2,sides=10)
            parts.obj(fang,'Presa recurva '+str(side),[ivory],'Head',smooth=True)
        return

    face=next(o for o in root.children_recursive if 'Rosto esculpido' in o.name)
    for v in face.data.vertices:
        x,y,z=v.co
        # Define the cheek planes below the eyes while keeping eyelids and teeth seated.
        cheek=math.exp(-((abs(x)-.34)/.11)**2-((z+.06)/.14)**2-((y+.27)/.28)**2)
        v.co.x+=math.copysign(.035*cheek,x)
        v.co.y-=.032*cheek
    if role=='Arqueiro':
        hood=next(o for o in root.children_recursive if 'Capuz de cacador' in o.name)
        for v in hood.data.vertices:
            x,y,z=v.co
            tip=max(0,(z-2.76)/.44)**1.65
            v.co.y+=.24*tip
            v.co.z-=.065*tip
        # Match the two existing seams to the new swept-back hood.
        for seam in [o for o in root.children_recursive if 'Costura do capuz' in o.name]:
            for v in seam.data.vertices:
                tip=max(0,(v.co.z-2.76)/.44)**1.65
                v.co.y+=.24*tip
                v.co.z-=.065*tip
        shell(parts,'Gola de folhas','Chest',
              [(0,.02,2.17,.35,.32,0),(0,.02,2.05,.51,.36,0),
               (0,.04,1.87,.63,.40,-.13),(0,.04,1.84,.62,.39,-.13)], [moss,leaf,moss])
        for i in range(5):
            a=math.pi*(1.0+i/6)
            x,y=.51*math.cos(a),.39*math.sin(a)
            parts.line('Nervura '+str(i),[(x*.76,y*.78,2.08),(x,y,1.91),(x*1.12,y*1.08,1.81)],.012,brass,'Chest')
        for top in (False,True):
            bone='BowTop' if top else 'BowBottom'
            end=2.40 if top else .08
            sign=-1 if top else 1
            parts.line('Ponteira de chifre '+bone,[(.65,-.34,end),(.69,-.34,end+sign*.09),
                       (.735,-.34,end+sign*.18)],.042,ivory,bone)
        # One notched flight feather tucked into the hood, with a visible central shaft.
        feather=[(-.32,-.08,2.80),(-.42,.08,2.84),(-.49,.13,2.94),(-.47,.13,2.92),
                 (-.53,.23,3.04),(-.48,.39,3.18),(-.39,.35,3.04),(-.39,.23,2.94)]
        badge(parts,'Pena de batedor','Head',feather,(-.46,.17,2.98),[leaf,ivory])
        parts.line('Haste da pena',[feather[0],(-.46,.17,2.98),feather[5]],.012,brass,'Head')
        parts.oval('Fecho de âmbar',(-.12,-.37,2.02),(.074,.036,.07),light,'Chest')
    elif role=='Escudeiro':
        for side in (-1,1):
            def face_point(u,z):
                return (-.69+side*u,-.535,z)
            badge(parts,'Asa de bronze '+str(side),'Hand.L',
                  [face_point(.12,1.52),face_point(.32,1.94),face_point(.40,1.98),
                   face_point(.36,1.68),face_point(.22,1.44)],(-.69+side*.27,-.60,1.71),[light,brass])
            badge(parts,'Guarda da face '+str(side),'Head',
                  [(side*.42,-.29,2.81),(side*.51,-.20,2.76),(side*.49,-.26,2.48),
                   (side*.39,-.38,2.57)],(side*.49,-.34,2.65),[steel,edge])
        parts.line('Friso do elmo',[(0,-.48,2.78),(0,-.34,3.02),(0,-.04,3.17),(0,.20,3.06)],.044,brass,'Head')
    else:
        # Offset overlapping steel scales below the existing spiked shoulder.
        for j in range(2):
            cx,z=-.48-.065*j,1.99-.13*j
            shell(parts,'Lâmina do ombro '+str(j),'UpperArm.L',
                  [(cx,.015,z+.05,.20,.20,0),(cx,.015,z,.26,.25,0),
                   (cx,.015,z-.095,.25,.24,-.025),(cx,.015,z-.115,.245,.235,-.025)],
                  [steel,steel,brass],12)
        shell(parts,'Faixa de guerra','Pelvis',
              [(0,.03,1.29,.30,.25,0),(0,.03,1.24,.345,.275,0),
               (0,.03,1.13,.34,.27,-.018)], [brass,oxblood],18)
        badge(parts,'Ponta da faixa','Pelvis',
              [(-.25,-.19,1.21),(-.06,-.245,1.18),(-.16,-.29,.82),(-.32,-.23,.76)],
              (-.18,-.295,1.07),[oxblood,oxblood])
        # A diagonal baldric ties the shoulder armour to the waist.
        ribbon=Mesh()
        sections=[(-.33,-.19,1.99),(-.22,-.286,1.85),(-.04,-.318,1.64),(.13,-.281,1.43),(.24,-.20,1.28)]
        for a,b in zip(sections,sections[1:]):
            offset=Vector((.051,0,.036))
            ribbon.polygon([Vector(a)-offset,Vector(b)-offset,Vector(b)+offset,Vector(a)+offset])
        bal=parts.obj(ribbon,'Bandoleira de couro',[oxblood],'Chest')
        bal.modifiers.new('Couro grosso','SOLIDIFY').thickness=.025
        parts.oval('Broche da faixa',(-.22,-.206,1.22),(.070,.046,.070),light,'Pelvis')


def main():
    scene=bpy.context.scene
    if scene.name=='Goblin Saqueador - Corrida':
        lineup=[('Goblin Saqueador','Soldado')]
        output='soldado_de_campanha.blend'
    elif scene.name=='Unites War - Tropas animadas':
        lineup=[('Goblin Arqueiro - Goblin Saqueador','Arqueiro'),
                ('Goblin Guardiao - Goblin Saqueador','Escudeiro'),('Ogro - Corpo novo','Ogro')]
        output='tropas_de_campanha.blend'
    else:
        raise ValueError(scene.name)
    palette=[material(name,rgb,.63,metal) for name,rgb,metal in [
        ('Bronze antigo',(151,96,45),.54),('Latão polido',(215,168,85),.62),
        ('Ferro azulado',(66,77,78),.6),('Aço batido',(141,151,144),.61),
        ('Linho de mata',(47,73,48),0),('Verde de samambaia',(102,125,68),0),
        ('Couro de garança',(133,54,40),0),('Marfim envelhecido',(211,187,133),0)]]
    for name,role in lineup:
        detail_unit(scene,scene.objects[name],role,palette)
    bpy.context.preferences.filepaths.save_version=0
    bpy.ops.wm.save_as_mainfile(filepath=str(Path(bpy.data.filepath).with_name(output)),compress=True)


if __name__=='__main__':
    main()
