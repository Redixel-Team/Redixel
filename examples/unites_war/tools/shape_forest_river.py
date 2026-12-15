"""Refit the stream and its banks in the saved forest. Run with Blender -b source.blend -P this_file."""
import math
import runpy
from pathlib import Path

import bmesh
import bpy

TOOLS = Path(__file__).resolve().parent
OUT = TOOLS.parent / 'fontes' / 'floresta'
helpers = runpy.run_path(str(TOOLS / 'build_forest_scene.py'))
point, ground, linear, Mesh = (helpers[name] for name in ('point', 'ground', 'linear', 'Mesh'))
STEPS = 48
ROCKS = [(0.35, -.57, .9), (.60, .58, 2.6), (.795, -.61, 4.0)]


def section(t):
    """World-space left bank, right bank and screen y, ordered downstream."""
    x = 1111 + 132*t + 20*(1-t)**16 + 18*math.sin(2*math.pi*t)*math.sin(math.pi*t)
    width = 1.1 + 73*t**1.52
    left = x - width*(1 + .09*math.sin(12*t))
    right = x + width*(1 + .08*math.sin(14*t+.6))
    return left, right, 241 + 151*t


def depth(t):
    return 20.5 - 17.9*t


def river_surface(collection):
    # Continuous vertex colour across the channel: pale mineral shallows,
    # deeper blue-green water and long, irregular submerged ribbons.
    mat = bpy.data.objects['Rio - agua no vale'].active_material.copy()
    mat.name = 'Rio - agua corrente'
    bsdf = mat.node_tree.nodes['Principled BSDF']
    color = mat.node_tree.nodes.new('ShaderNodeVertexColor')
    color.layer_name = 'Profundidade'
    mat.node_tree.links.new(color.outputs['Color'], bsdf.inputs['Base Color'])
    verts, faces, colors = [], [], []
    columns = 28
    for i in range(STEPS+1):
        t = i/STEPS
        left, right, y = section(t)
        for j in range(columns+1):
            u = j/columns
            x = left + (right-left)*u
            verts.append(point(x, y, depth(t)))
            edge = (1-abs(2*u-1)**2.7)**.85
            streak = math.sin(27*u+2.4*math.sin(6*t)) + .55*math.sin(46*u-7*t)
            glimmer = 3*math.sin(26*t+6*u)*math.sin(16*u+3*t)
            shallow, deep = (140,182,155), (53,130,143)
            colors.append([linear(shallow[k]*(1-edge) + deep[k]*edge + 5*streak + glimmer) for k in range(3)] + [1])
            if i and j:
                n = len(verts)-1
                faces.append((n-columns-2, n-1, n, n-columns-1))
    mesh=bpy.data.meshes.new('Rio - leito sinuoso')
    mesh.from_pydata(verts, [], faces)
    mesh.update()
    attr=mesh.color_attributes.new(name='Profundidade',type='FLOAT_COLOR',domain='POINT')
    attr.data.foreach_set('color',[c for rgba in colors for c in rgba])
    obj=bpy.data.objects.new('Rio - agua corrente no leito',mesh)
    collection.objects.link(obj)
    obj.data.materials.append(mat)
    obj['river_row_size']=columns+1



def valley_banks(scene, collection):
    # Both the ridge grid (17 units) and the forest floor grid (10 units)
    # have vertices at these boundaries. Replace just this strip, joining
    # the original topography at the two seams without overlapping surfaces.
    xmin,xmax=900,1410
    floor=scene.objects['Floresta - solo sob as arvores']
    hills=[scene.objects[f'Colina {i+1} - relevo ondulado'] for i in range(3)]
    seam_normals={}
    for side in (xmin,xmax):
        for obj in [*hills,floor]:
            # Keep the shading of the original large, smooth-shaded ridge faces
            # where the finer valley grid meets them.
            for v in obj.data.vertices:
                if abs(v.co.x*40-side)<.01 and v.co.z>-5.99:
                    seam_normals[side,round(v.co.y,2)] = v.normal.copy()
    for obj in [floor,*hills]:
        normals={tuple(v.co):v.normal.copy() for v in obj.data.vertices}
        bm=bmesh.new()
        bm.from_mesh(obj.data)
        cut=[f for f in bm.faces if xmin < f.calc_center_median().x*40 < xmax]
        bmesh.ops.delete(bm,geom=cut,context='FACES')
        bm.to_mesh(obj.data)
        bm.free()
        obj.data.update()
        obj.data.normals_split_custom_set_from_vertices([normals[tuple(v.co)] for v in obj.data.vertices])

    # Every row reaches both banks. The closely spaced depth rows are the
    # cliff faces between the original hills. Their step tapers out at the water.
    hill_y=lambda x: 28*math.sin(x/185)
    profiles=[(20.5,242,0),(17,252,0),(16.9,272,1),(13.4,282,1),
              (13.3,302,2),(9.8,312,2),(9.4,None,3),(2.9,None,3)]
    mats=[ob.active_material for ob in [*hills,floor]]
    terrain_colors=[m.node_tree.nodes['Principled BSDF'].inputs['Base Color'].default_value[:3] for m in mats]
    wet=[linear(c) for c in (143,153,119)]
    verts, faces, colors = [], [], []
    edge_normals=[]
    def elevation(x,d,crest):
        return ground(x)-9-(d-2.9)*6.4 if crest is None else crest+hill_y(x)

    for seg,((far,back,mi),(near,front,mj)) in enumerate(zip(profiles,profiles[1:])):
        steps=math.ceil((far-near)/.24)
        for i in range(0 if seg==0 else 1,steps+1):
            f=i/steps
            d=far+(near-far)*f
            t=(20.5-d)/17.9
            left,right,y=section(t)
            def shore(edge,side,limit):
                gravel=.4+t*(1.8+.55*math.sin(21*t+side))
                inner=[edge+side*v for v in (0,gravel,gravel+1.9,7,14,25,42,62,80)]
                start=inner[-1]
                return inner+[start+(limit-start)*k/12 for k in range(1,13)]
            xs=shore(left,-1,xmin)[::-1]+[(left+right)/2]+shore(right,1,xmax)
            for j,x in enumerate(xs):
                off=max(left-x,x-right)
                weight=min(1,max(0,off/67))
                weight=weight**2*(3-2*weight)
                natural=elevation(x,far,back)*(1-f)+elevation(x,near,front)*f
                local=y+2 if off<0 else y-.25-min(3,off*.20)
                h=local+(natural-local)*weight
                # The wet edge sits just below the water plane.
                if abs(off)<.001:
                    h=y+.06
                verts.append(point(x,h,d))
                side=xmin if x-xmin < xmax-x else xmax
                blend=max(0,1-abs(x-side)/65)
                old_normal=seam_normals[side,far].lerp(seam_normals[side,near],f)
                edge_normals.append((old_normal,blend))
                # A visible terrace face belongs to the ridge behind it.
                tint_mix=f if mi==mj or d<9.8 else f*(1-weight)
                grass=[a+(b-a)*tint_mix for a,b in zip(terrain_colors[mi],terrain_colors[mj])]
                mud=max(0,1-max(0,off)/(.9+3.1*t))
                colors.append([c+(w-c)*mud for c,w in zip(grass,wet)]+[1])
                n=len(verts)-1
                if n>=len(xs) and j:
                    faces.append((n-len(xs)-1,n-1,n,n-len(xs)))
    mesh=bpy.data.meshes.new('Rio - vertentes do vale')
    mesh.from_pydata(verts,[],faces)
    mesh.update()
    attr=mesh.color_attributes.new(name='Margem',type='FLOAT_COLOR',domain='POINT')
    attr.data.foreach_set('color',[c for col in colors for c in col])
    mat=floor.active_material.copy()
    mat.name='Rio - relva e cascalho'
    color=mat.node_tree.nodes.new('ShaderNodeVertexColor')
    color.layer_name='Margem'
    mat.node_tree.links.new(color.outputs['Color'],mat.node_tree.nodes['Principled BSDF'].inputs['Base Color'])
    obj=bpy.data.objects.new('Rio - encostas e margens',mesh)
    collection.objects.link(obj)
    obj.data.materials.append(mat)
    for face in mesh.polygons:
        face.use_smooth=True
    mesh.normals_split_custom_set_from_vertices([
        v.normal.lerp(normal,blend).normalized() for v,(normal,blend) in zip(mesh.vertices,edge_normals)
    ])


def rocks(collection):
    # Each basalt outcrop has a damp base sitting below the surface.
    for index,(t,u,r) in enumerate(ROCKS):
        left,right,y=section(t)
        x=(left+right)/2 + u*(right-left)/2
        for n,(dx,dy,size) in enumerate([(0,0,1), (1.5,.3,.48), (-1.1,.45,.34)]):
            bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=1, radius=1,
                location=point(x+dx*r,y+dy*r-.15*r,depth(t)-.025))
            ob=bpy.context.object
            ob.name=f'Rio - seixo {index+1}.{n+1}'
            if n==0:
                ob['wake_radius']=r
            for old in list(ob.users_collection):
                old.objects.unlink(ob)
            collection.objects.link(ob)
            ob.scale=(1.55*r*size/40,.75*r*size/40,.85*r*size/40)
            ob.rotation_euler.z=index*1.2+n
            for name in ['Pedra sombra','Pedra cinza oliva','Pedra clara']:
                ob.data.materials.append(next(m for m in bpy.data.materials if m.name.split('.')[0]=='Floresta - '+name))
            for face in ob.data.polygons:
                face.material_index=2 if face.normal.z>.65 else int(face.normal.z>.05)


def reeds(collection):
    # Small groups at alternating shorelines make the waterline readable.
    blades=Mesh()
    for n,(t,side) in enumerate([(.31,-1),(.49,1),(.62,-1),(.68,1),(.83,-1),(.85,1)]):
        left,right,y=section(t)
        x=left if side<0 else right
        for i in range(8):
            phase=i*2.399+n
            size=(.7+2.8*t)*(.52+.48*abs(math.sin(phase)))
            base=point(x+side*(1.2+math.sin(phase)*2*t), y-.16, depth(t)+.012*math.cos(phase))
            width=.18*size/40
            tip=base.copy()
            tip.x+=math.sin(phase)*size*.51/40
            tip.z+=size/40
            a,b=base.copy(),base.copy()
            a.x-=width
            b.x+=width
            blades.polygon([a,b,tip],i%2)
    grass=bpy.data.objects['Terreno - borda de grama'].data.materials
    blades.object('Rio - juncos nas margens',collection,[grass[0],grass[1]])


def main():
    scene = bpy.data.scenes['Unites War - Floresta 3D']
    bpy.context.window.scene = scene
    old = bpy.data.collections['FLORESTA - 04 - Rio']
    scene.collection.children.unlink(old)
    collection=bpy.data.collections.new('FLORESTA - 04 - Rio e margens')
    scene.collection.children.link(collection)
    river_surface(collection)
    valley_banks(scene,collection)
    rocks(collection)
    reeds(collection)
    scene.camera=scene.objects['Camera - Vale e rio']
    bpy.ops.object.select_all(action='DESELECT')
    bpy.context.preferences.filepaths.save_version=0
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT/'vale_do_rio.blend'),compress=True)


if __name__=='__main__':
    main()
