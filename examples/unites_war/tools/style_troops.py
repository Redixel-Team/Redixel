"""Give the goblin troops the ogre's procedural materials, in any .blend that holds them.

blender -b <file.blend> --python-exit-code 1 --python examples/unites_war/tools/style_troops.py -- \
  [--save | --save-copy <path>]

Works on the saqueador (soldado_de_campanha.blend), the archer and guard
(tropas_de_campanha.blend), their falls (tropas/quedas/quedas_de_campanha.blend) and
the boar knight (cavaleiro_javali.blend). Each flat material of a troop becomes a
'Goblins | ...' copy with the same base colour, plus:

- large soft noise between darker and lighter shades of that colour;
- darkening in the cavities, from ambient occlusion;
- worn, lighter edges on metal and leather, from the bevel normal;
- grain on wood, and a fine weave on cloth and fur;
- a little subsurface light on skin, which also darkens toward the feet;
- roughness that varies with the same noise.

The ogre already has its own 'Ogro | ...' materials and is left alone, as are
the eyes, the mouth and the scars. Without --save nothing is written; a second
run finds the troops already styled and changes nothing.
"""

import sys

import bpy

ROOTS = ('Goblin Saqueador', 'Goblin Arqueiro - Goblin Saqueador',
         'Goblin Guardiao - Goblin Saqueador', 'Cavaleiro e javali')
PREFIX = 'Goblins | '

# Material name after its 'Saqueador | ' or 'Tropas | ' prefix: its kind.
KINDS = {
    'Pele verde musgo': 'skin', 'Rosto verde': 'skin', 'Sombras da pele': 'skin',
    'Interior das orelhas': 'skin', 'Focinho terroso': 'skin',
    'Pelo castanho': 'fur', 'Pelo dourado': 'fur', 'Cerdas de carvão': 'fur',
    'Bordas de ferro gastas': 'metal', 'Ferro negro': 'metal', 'Ferro azulado': 'metal',
    'Aço batido': 'metal', 'Aço da cavalaria': 'metal', 'Ferro da adaga': 'metal', 'Fio de aco': 'metal',
    'Latao envelhecido': 'brass', 'Bronze antigo': 'brass', 'Bronze da cavalaria': 'brass',
    'Latão polido': 'brass',
    'Couro castanho': 'leather', 'Couro gasto': 'leather', 'Couro encerado': 'leather',
    'Couro de garança': 'leather', 'Couro nas bordas': 'leather',
    'Calcas escuras': 'cloth', 'Faixas de linho': 'cloth', 'Tecido vinho': 'cloth',
    'Tunica verde oliva': 'cloth', 'Lã cor de vinho': 'cloth', 'Linho de mata': 'cloth',
    'Linho verde escuro': 'cloth', 'Verde de samambaia': 'cloth', 'Orla de ocre': 'cloth',
    'Insignia ocre': 'cloth',
    'Freixo oleado': 'wood', 'Madeira envelhecida': 'wood',
    'Ferrugem antiga': 'rust',
    'Presas marfim': 'bone', 'Marfim das presas': 'bone', 'Marfim envelhecido': 'bone',
    'Cascos de ardósia': 'bone',
}

# Per kind: shade below and above the base colour, roughness spread, noise
# scale, cavity occlusion, edge wear (lightening factor, bevel radius), grain,
# darkening toward the feet and subsurface weight.
STYLE = {
    'skin':    dict(shades=(.62, 1.32), spread=(-.08, .06), noise=4, ao=(.25, .85), gradient=.38, sss=.12),
    'fur':     dict(shades=(.55, 1.40), spread=(-.04, .04), noise=22, ao=(.25, .85), gradient=.30),
    'metal':   dict(shades=(.62, 1.30), spread=(-.12, .08), noise=8, ao=(.20, .75), edge=(3.4, .045)),
    'brass':   dict(shades=(.60, 1.30), spread=(-.12, .06), noise=9, ao=(.20, .75), edge=(2.4, .035)),
    'leather': dict(shades=(.58, 1.38), spread=(-.08, .08), noise=9, ao=(.20, .80), edge=(2.2, .025)),
    'cloth':   dict(shades=(.62, 1.35), spread=(-.04, .04), noise=10, ao=(.22, .85)),
    'wood':    dict(shades=(.50, 1.45), spread=(-.05, .08), noise=3, ao=(.18, .70), grain=True),
    'rust':    dict(shades=(.58, 1.38), spread=(-.06, .06), noise=12, ao=(.18, .70)),
    'bone':    dict(shades=(.75, 1.15), spread=(-.06, .06), noise=6, ao=(.15, .75)),
}


def principled(material):
    return next((n for n in material.node_tree.nodes if n.bl_idname == 'ShaderNodeBsdfPrincipled'), None)


def scaled(color, k):
    return tuple(min(1.0, c * k) for c in color[:3]) + (1.0,)


def build(name, base, roughness, metallic, kind):
    """The recipe of the ogre's 'Ogro | ...' materials, around `base`."""
    s = STYLE[kind]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    N, L = nt.nodes.new, nt.links.new
    out = N('ShaderNodeOutputMaterial'); out.location = (1200, 0)
    bsdf = N('ShaderNodeBsdfPrincipled'); bsdf.location = (900, 0)
    L(bsdf.outputs['BSDF'], out.inputs['Surface'])
    tc = N('ShaderNodeTexCoord'); tc.location = (-1000, 0)
    if s.get('grain'):
        tex = N('ShaderNodeTexWave'); tex.wave_type = 'BANDS'; tex.bands_direction = 'Z'
        tex.inputs['Scale'].default_value = s['noise']
        tex.inputs['Distortion'].default_value = 6.0
        tex.inputs['Detail'].default_value = 2.0
    else:
        tex = N('ShaderNodeTexNoise')
        tex.inputs['Scale'].default_value = s['noise']
        tex.inputs['Detail'].default_value = 3.0
        tex.inputs['Roughness'].default_value = .45
    tex.location = (-750, 200)
    L(tc.outputs['Generated'], tex.inputs['Vector'])
    fac = tex.outputs['Fac']
    ramp = N('ShaderNodeValToRGB'); ramp.location = (-500, 200)
    e = ramp.color_ramp.elements
    e[0].position, e[0].color = .3, scaled(base, s['shades'][0])
    e[1].position, e[1].color = .7, scaled(base, s['shades'][1])
    e.new(.5).color = scaled(base, 1.0)
    L(fac, ramp.inputs['Fac'])
    color = ramp.outputs['Color']
    if s.get('gradient'):
        # Darker toward the feet keeps the head readable at sprite size.
        sep = N('ShaderNodeSeparateXYZ'); sep.location = (-750, -150)
        L(tc.outputs['Generated'], sep.inputs['Vector'])
        mr = N('ShaderNodeMapRange'); mr.location = (-500, -150)
        mr.inputs['From Min'].default_value, mr.inputs['From Max'].default_value = 0.0, .6
        mr.inputs['To Min'].default_value, mr.inputs['To Max'].default_value = s['gradient'], 0.0
        L(sep.outputs['Z'], mr.inputs['Value'])
        mix = N('ShaderNodeMix'); mix.data_type = 'RGBA'; mix.blend_type = 'MULTIPLY'; mix.location = (-250, 100)
        mix.inputs['B'].default_value = (.45, .45, .45, 1)
        L(mr.outputs['Result'], mix.inputs['Factor']); L(color, mix.inputs['A'])
        color = mix.outputs['Result']
    ao = N('ShaderNodeAmbientOcclusion'); ao.location = (-250, -200)
    ao.inputs['Distance'].default_value = s['ao'][0]
    ao.samples = 8
    inv = N('ShaderNodeMath'); inv.operation = 'SUBTRACT'; inv.location = (0, -200)
    inv.inputs[0].default_value = 1.0
    L(ao.outputs['AO'], inv.inputs[1])
    pw = N('ShaderNodeMath'); pw.operation = 'MULTIPLY'; pw.location = (150, -200)
    pw.inputs[1].default_value = s['ao'][1]
    L(inv.outputs['Value'], pw.inputs[0])
    dirt = N('ShaderNodeMix'); dirt.data_type = 'RGBA'; dirt.blend_type = 'MULTIPLY'; dirt.location = (300, 100)
    dirt.inputs['B'].default_value = (.25, .22, .2, 1)
    L(pw.outputs['Value'], dirt.inputs['Factor']); L(color, dirt.inputs['A'])
    color = dirt.outputs['Result']
    worn = None
    if s.get('edge'):
        lighten, radius = s['edge']
        bev = N('ShaderNodeBevel'); bev.location = (-250, -450); bev.samples = 8
        bev.inputs['Radius'].default_value = radius
        geo = N('ShaderNodeNewGeometry'); geo.location = (-250, -600)
        dot = N('ShaderNodeVectorMath'); dot.operation = 'DOT_PRODUCT'; dot.location = (0, -450)
        L(bev.outputs['Normal'], dot.inputs[0]); L(geo.outputs['Normal'], dot.inputs[1])
        em = N('ShaderNodeMapRange'); em.location = (150, -450)
        em.inputs['From Min'].default_value, em.inputs['From Max'].default_value = .998, .95
        L(dot.outputs['Value'], em.inputs['Value'])
        emix = N('ShaderNodeMix'); emix.data_type = 'RGBA'; emix.location = (550, 100)
        emix.inputs['B'].default_value = tuple(min(1, c * lighten + .04) for c in base[:3]) + (1,)
        L(em.outputs['Result'], emix.inputs['Factor']); L(color, emix.inputs['A'])
        color = emix.outputs['Result']
        worn = em.outputs['Result']
    L(color, bsdf.inputs['Base Color'])
    rr = N('ShaderNodeMapRange'); rr.location = (550, -250)
    low, high = s['spread']
    rr.inputs['To Min'].default_value = max(0, roughness + low)
    rr.inputs['To Max'].default_value = min(1, roughness + high)
    L(fac, rr.inputs['Value'])
    if worn is not None:
        # Rubbed edges are a little shinier.
        rm = N('ShaderNodeMath'); rm.operation = 'MULTIPLY_ADD'; rm.location = (700, -250)
        L(worn, rm.inputs[0]); rm.inputs[1].default_value = -.2
        L(rr.outputs['Result'], rm.inputs[2])
        L(rm.outputs['Value'], bsdf.inputs['Roughness'])
    else:
        L(rr.outputs['Result'], bsdf.inputs['Roughness'])
    bsdf.inputs['Metallic'].default_value = metallic
    if s.get('sss'):
        bsdf.inputs['Subsurface Weight'].default_value = s['sss']
        bsdf.inputs['Subsurface Radius'].default_value = (1.0, .35, .2)
        bsdf.inputs['Subsurface Scale'].default_value = .05
    m['estilo'] = kind
    return m


def short_name(material):
    name = material.name
    if name[-4:-3] == '.' and name[-3:].isdigit():
        name = name[:-4]
    return name.split(' | ', 1)[-1]


def style(roots):
    built = {}
    swapped = 0
    for root in roots:
        for obj in [root, *root.children_recursive]:
            if obj.type != 'MESH':
                continue
            for slot in obj.material_slots:
                source = slot.material
                if source is None or source.name.startswith(PREFIX):
                    continue
                kind = KINDS.get(short_name(source))
                bsdf = principled(source) if source.use_nodes else None
                if kind is None or bsdf is None or bsdf.inputs['Base Color'].is_linked:
                    continue
                if source.name not in built:
                    base = tuple(bsdf.inputs['Base Color'].default_value)
                    name = PREFIX + short_name(source)
                    built[source.name] = bpy.data.materials.get(name) or build(
                        name, base, bsdf.inputs['Roughness'].default_value,
                        bsdf.inputs['Metallic'].default_value, kind)
                slot.material = built[source.name]
                swapped += 1
    return swapped, sorted({m.name for m in built.values()})


def main():
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    roots = [bpy.data.objects[name] for name in ROOTS if name in bpy.data.objects]
    assert roots, 'No goblin troop in ' + bpy.data.filepath
    swapped, names = style(roots)
    print('STYLED', bpy.data.filepath, [r.name for r in roots], swapped, 'slots', len(names), 'materials', flush=True)
    if '--save' in args:
        bpy.ops.wm.save_mainfile(compress=True)
        print('SAVED', bpy.data.filepath, flush=True)
    elif '--save-copy' in args:
        path = args[args.index('--save-copy') + 1]
        bpy.ops.wm.save_as_mainfile(filepath=path, copy=True, compress=True)
        print('SAVED_COPY', path, flush=True)


if __name__ == '__main__':
    main()
