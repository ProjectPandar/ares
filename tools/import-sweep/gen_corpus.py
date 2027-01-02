#!/usr/bin/env python3
"""Generate the TODO 821 import-sweep corpus (deterministic, seed in manifest)."""
import argparse
import json
import math
import random
import shutil
import struct
import zipfile
import zlib
from pathlib import Path
from xml.sax.saxutils import escape

SEED = 20270101
EXTS = {'.stl', '.obj', '.amf', '.3mf', '.step', '.stp', '.drc', '.zip'}
ROOT = Path(__file__).resolve().parents[2]


def write_bytes(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def stl_triangles(size=10.0):
    h = size / 2.0
    v = [(-h, -h, -h), (h, -h, -h), (h, h, -h), (-h, h, -h),
         (-h, -h, h), (h, -h, h), (h, h, h), (-h, h, h)]
    faces = [(0, 2, 1), (0, 3, 2), (4, 5, 6), (4, 6, 7),
             (0, 1, 5), (0, 5, 4), (2, 3, 7), (2, 7, 6),
             (0, 4, 7), (0, 7, 3), (1, 2, 6), (1, 6, 5)]
    out = []
    for a, b, c in faces:
        out.append((v[a], v[b], v[c]))
    return out


def tetra_triangles(size=10.0):
    p = [(0.0, 0.0, 0.0), (size, 0.0, 0.0), (0.0, size, 0.0), (0.0, 0.0, size)]
    return [(p[0], p[2], p[1]), (p[0], p[1], p[3]), (p[1], p[2], p[3]), (p[2], p[0], p[3])]


def binary_stl(tris, header=b'generated', attr=0, count=None, truncate=None, extra=b''):
    head = header[:80].ljust(80, b' ')
    n = len(tris) if count is None else count
    out = bytearray(head + struct.pack('<I', n))
    for a, b, c in tris:
        out += struct.pack('<12fH', 0.0, 0.0, 0.0, *a, *b, *c, attr)
    out += extra
    if truncate is not None:
        out = out[:truncate]
    return bytes(out)


def ascii_stl(tris, keyword='solid', newline='\n', endsolid=True, name='model'):
    lines = [f'{keyword} {name}']
    for a, b, c in tris:
        lines += ['  facet normal 0 0 0', '    outer loop']
        for p in (a, b, c):
            lines.append(f'      vertex {p[0]} {p[1]} {p[2]}')
        lines += ['    endloop', '  endfacet']
    if endsolid:
        lines.append(f'endsolid {name}')
    return (newline.join(lines) + newline).encode()


def obj_cube(size=10.0):
    h = size / 2.0
    v = [(-h, -h, -h), (h, -h, -h), (h, h, -h), (-h, h, -h),
         (-h, -h, h), (h, -h, h), (h, h, h), (-h, h, h)]
    f = [(1, 4, 3, 2), (5, 6, 7, 8), (1, 2, 6, 5), (3, 4, 8, 7), (1, 5, 8, 4), (2, 3, 7, 6)]
    lines = ['# generated']
    lines += [f'v {x} {y} {z}' for x, y, z in v]
    lines += ['f ' + ' '.join(map(str, q)) for q in f]
    return '\n'.join(lines) + '\n'


def amf_xml(unit='millimeter', objects=None, constellation=False):
    objects = objects or [{'id': 1, 'name': 'cube', 'tris': stl_triangles(10.0)}]
    lines = ['<?xml version="1.0" encoding="UTF-8"?>', f'<amf unit="{unit}">']
    if constellation:
        lines += ['<constellation id="0">']
        for i, o in enumerate(objects, 1):
            lines.append(f'<instance objectid="{o["id"]}"><deltax>{i}</deltax><deltay>0</deltay><deltaz>0</deltaz><rx>0</rx><ry>0</ry><rz>0</rz></instance>')
        lines += ['</constellation>']
    lines.append('<object id="1">')
    for o in objects:
        lines.append(f'<mesh><vertices>')
        verts = []
        for a, b, c in o['tris']:
            for p in (a, b, c):
                if p not in verts:
                    verts.append(p)
        for x, y, z in verts:
            lines.append(f'<vertex><coordinates><x>{x}</x><y>{y}</y><z>{z}</z></coordinates></vertex>')
        lines.append('</vertices><triangles>')
        idx = {p: i for i, p in enumerate(verts)}
        for a, b, c in o['tris']:
            lines.append(f'<triangle><v1>{idx[a]}</v1><v2>{idx[b]}</v2><v3>{idx[c]}</v3></triangle>')
        lines.append('</triangles></mesh>')
    lines += ['</object>', '</amf>']
    return '\n'.join(lines).encode()


def model_xml(objects_xml, build_xml, unit='millimeter', extra_ns='', extra_attr=''):
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        f'<model unit="{unit}" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"{extra_ns} {extra_attr}>\n'
        f'<resources>{objects_xml}</resources>{build_xml}</model>\n'
    ).encode()


def mesh_obj(oid, tris, name='cube', otype='model', extra=''):
    verts = []
    for a, b, c in tris:
        for p in (a, b, c):
            if p not in verts:
                verts.append(p)
    idx = {p: i for i, p in enumerate(verts)}
    vs = ''.join(f'<vertex x="{x}" y="{y}" z="{z}"/>' for x, y, z in verts)
    ts = ''.join(f'<triangle v1="{idx[a]}" v2="{idx[b]}" v3="{idx[c]}"/>' for a, b, c in tris)
    return (f'<object id="{oid}" name="{escape(name)}" type="{otype}"{extra}>'
            f'<mesh><vertices>{vs}</vertices><triangles>{ts}</triangles></mesh></object>')


def write_3mf(path, model, app='OrcaSlicer-2.5.5', extra=None, relationships=None, second_model=None):
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    ct = ('<?xml version="1.0" encoding="UTF-8"?>\n'
          '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
          '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
          '<Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>'
          '<Default Extension="config" ContentType="text/xml"/>'
          '</Types>')
    rels = ('<?xml version="1.0" encoding="UTF-8"?>\n'
            '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
            '<Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>'
            '</Relationships>')
    with zipfile.ZipFile(path, 'w', zipfile.ZIP_DEFLATED) as z:
        z.writestr('[Content_Types].xml', ct)
        z.writestr('_rels/.rels', rels)
        z.writestr('3D/3dmodel.model', model)
        if second_model:
            z.writestr('3D/other.model', second_model)
            z.writestr('3D/_rels/3dmodel.model.rels', relationships or '')
        if extra:
            for name, data in extra.items():
                z.writestr(name, data)


def raw_zip(path, entries):
    # entries: list of (bytes name, bytes data, utf8_flag)
    out = bytearray()
    central = bytearray()
    for name, data, utf8 in entries:
        crc = zlib.crc32(data) & 0xffffffff
        flags = 0x800 if utf8 else 0
        local = struct.pack('<IHHHHHIIIHH', 0x04034b50, 20, flags, 0, 0, 0, crc, len(data), len(data), len(name), 0)
        off = len(out)
        out += local + name + data
        central += struct.pack('<IHHHHHHIIIHHHHHII', 0x02014b50, 20, 20, flags, 0, 0, 0, crc, len(data), len(data), len(name), 0, 0, 0, 0, 0, off) + name
    end = struct.pack('<IHHHHIIH', 0x06054b50, 0, 0, len(entries), len(entries), len(central), len(out), 0)
    path.write_bytes(bytes(out + central + end))


def gen(root):
    corpus = root / 'corpus'
    if corpus.exists():
        shutil.rmtree(corpus)
    corpus.mkdir(parents=True)
    manifest = []
    rng = random.Random(SEED)

    def add(path, group, origin, description):
        rel = path.relative_to(corpus).as_posix()
        manifest.append({'id': rel, 'path': rel, 'group': group, 'origin': origin, 'description': description, 'seed': SEED})

    def gen_file(name, group, desc, data):
        p = corpus / 'generated' / name
        write_bytes(p, data)
        add(p, group, 'generated', desc)

    # a) source corpus
    def copy_file(src, group, origin):
        rel = src.relative_to(ROOT)
        dst = corpus / 'source' / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, dst)
        add(dst, group, origin, '')

    for d in [ROOT / 'OrcaSlicer/tests/data']:
        for p in sorted(d.rglob('*')):
            if p.is_file() and p.suffix.lower() in EXTS:
                copy_file(p, 'source-tests-data', 'OrcaSlicer/tests/data')
    for d in [ROOT / 'OrcaSlicer/resources']:
        for p in sorted(d.rglob('*')):
            if p.is_file() and p.suffix.lower() in EXTS and '/profiles/' not in p.as_posix():
                copy_file(p, 'source-resources', 'OrcaSlicer/resources (non-profile)')
    for p in sorted((ROOT / 'tests/parity').iterdir()):
        if p.is_file() and p.suffix.lower() in EXTS:
            copy_file(p, 'source-parity', 'tests/parity top-level')
    for d in sorted((ROOT / 'tests/parity').glob('3mf-import-*')) + [ROOT / 'tests/parity/three-mf-geometry-import']:
        if not d.is_dir():
            continue
        for p in sorted(d.rglob('*')):
            if p.is_file() and p.suffix.lower() in EXTS:
                copy_file(p, 'source-parity-import', d.name)
    for d in [ROOT / 'tests/parity/drc', ROOT / 'tests/parity/export-stl-direct', ROOT / 'tests/parity/stl-closed-import-repair']:
        if d.is_dir():
            for p in sorted(d.rglob('*')):
                if p.is_file() and p.suffix.lower() in EXTS:
                    copy_file(p, 'source-parity-import', d.name)

    # b) generated variants
    tetra = tetra_triangles(10.0)
    cube = stl_triangles(10.0)
    gen_file('stl_ascii.stl', 'stl', 'ASCII tetrahedron', ascii_stl(tetra))
    gen_file('stl_binary.stl', 'stl', 'binary tetrahedron', binary_stl(tetra, b'binary tetra'))
    gen_file('stl_binary_solid_header.stl', 'stl', 'binary STL whose header starts with solid', binary_stl(tetra, b'solid binary tetra'))
    gen_file('stl_ascii_crlf.stl', 'stl', 'ASCII STL with CRLF', ascii_stl(tetra, newline='\r\n'))
    upper = ascii_stl(tetra).upper().replace(b'  FACET', b'\tFACET').replace(b'    OUTER LOOP', b'\t\tOUTER LOOP').replace(b'      VERTEX', b'\t\t\tVERTEX').replace(b'    ENDLOOP', b'\t\tENDLOOP').replace(b'  ENDFACET', b'\tENDFACET')
    gen_file('stl_ascii_upper_tabs.stl', 'stl', 'ASCII STL uppercase keywords and tabs', upper)
    gen_file('stl_ascii_missing_endsolid.stl', 'stl', 'ASCII STL without endsolid', ascii_stl(tetra, endsolid=False))
    two = ascii_stl(tetra, name='one') + ascii_stl(tetra, name='two')
    gen_file('stl_ascii_two_solids.stl', 'stl', 'two solids in one ASCII STL', two)
    raw_bin = binary_stl(tetra, b'binary tetra')
    gen_file('stl_binary_truncated.stl', 'stl', 'truncated binary STL', raw_bin[:-7])
    gen_file('stl_binary_count_too_large.stl', 'stl', 'binary STL count field too large', binary_stl(tetra, count=9))
    gen_file('stl_binary_count_too_small.stl', 'stl', 'binary STL count field too small', binary_stl(tetra, count=2))
    gen_file('stl_binary_zero_triangles.stl', 'stl', 'binary STL with zero triangles', binary_stl([], count=0))
    deg = tetra + [(tetra[0][0], tetra[0][0], tetra[0][0]), tetra[0]]
    gen_file('stl_degenerate_duplicate.stl', 'stl', 'binary STL with degenerate and duplicate triangles', binary_stl(deg, b'degenerate duplicate'))
    nan_tris = [(tuple(float('nan') if i == 0 else p[i] for i in range(3)), b, c) for a, b, c in tetra[:1] for p in (a, b, c)]
    # rebuild nan triangle explicitly
    nan_tris = [((float('nan'), 0.0, 0.0), (10.0, 0.0, 0.0), (0.0, 10.0, 0.0))] + tetra[1:]
    gen_file('stl_nan_vertex.stl', 'stl', 'binary STL with NaN vertex', binary_stl(nan_tris, b'nan vertex'))
    gen_file('stl_huge_1000mm.stl', 'stl', 'huge 1000 mm cube STL', binary_stl(stl_triangles(1000.0), b'huge 1000mm'))
    gen_file('stl_tiny_0.1mm.stl', 'stl', 'tiny 0.1 mm cube STL', binary_stl(stl_triangles(0.1), b'tiny 0.1mm'))
    gen_file('stl_magics_colors.stl', 'stl', 'binary STL with Magics COLOR header and attributes', binary_stl(tetra, b'COLOR=RGBA(255,0,0,255);', attr=0x0000ffff))

    gen_file('obj_quads.obj', 'obj', 'OBJ quads', obj_cube().encode())
    # polygon n-gon
    ngon = '\n'.join(['# polygon', 'v 0 0 0', 'v 10 0 0', 'v 12 5 0', 'v 8 10 0', 'v 2 10 0', 'v -2 5 0', 'f 1 2 3 4 5 6']) + '\n'
    gen_file('obj_polygons.obj', 'obj', 'OBJ hexagonal polygon face', ngon.encode())
    neg = '\n'.join(['# negative indices', 'v 0 0 0', 'v 10 0 0', 'v 0 10 0', 'v 0 0 10', 'f -4 -2 -3', 'f -4 -3 -1', 'f -3 -2 -1', 'f -2 -4 -1']) + '\n'
    gen_file('obj_negative_indices.obj', 'obj', 'OBJ negative face indices', neg.encode())
    forms = '\n'.join(['# vertex forms', 'v 0 0 0', 'v 10 0 0', 'v 0 10 0', 'vt 0 0', 'vt 1 0', 'vt 0 1', 'vn 0 0 1', 'f 1 2 3', 'f 1/1 2/2 3/3', 'f 1//1 2//1 3//1', 'f 1/1/1 2/2/1 3/3/1']) + '\n'
    gen_file('obj_all_vertex_forms.obj', 'obj', 'OBJ v/vt/vn in all four forms', forms.encode())
    cont = 'v 0 0 0\nv 10 0 0\nv 0 10 0\nv 0 0 10\nf 1 2 \\\n3\nf 1 2 4\nf 1 3 4\nf 2 3 4\n'
    gen_file('obj_line_continuation.obj', 'obj', 'OBJ line continuation in face', cont.encode())
    gen_file('obj_crlf.obj', 'obj', 'OBJ with CRLF', obj_cube().replace('\n', '\r\n').encode())
    gen_file('obj_missing_mtl.obj', 'obj', 'OBJ references missing MTL', ('mtllib missing.mtl\nusemtl mat\n' + obj_cube()).encode())
    gobj = 'g groupA\no objectOne\n' + obj_cube() + 'g groupB\no objectTwo\n' + obj_cube().replace('v ', 'v 20 ') + ''
    # second object offset x by 20 for valid geometry
    obj2 = []
    for line in obj_cube().splitlines():
        if line.startswith('v '):
            _, x, y, z = line.split()
            obj2.append(f'v {float(x)+20} {y} {z}')
        else:
            obj2.append(line)
    gobj = 'g groupA\no objectOne\n' + obj_cube() + 'g groupB\no objectTwo\n' + '\n'.join(obj2) + '\n'
    gen_file('obj_groups_objects.obj', 'obj', 'OBJ groups and two objects', gobj.encode())
    vc = '\n'.join(['# vertex colours', 'v 0 0 0 1 0 0', 'v 10 0 0 0 1 0', 'v 0 10 0 0 0 1', 'v 0 0 10 1 1 1', 'f 1 2 3', 'f 1 2 4', 'f 1 3 4', 'f 2 3 4']) + '\n'
    gen_file('obj_vertex_colors.obj', 'obj', 'OBJ vertex RGB colours', vc.encode())
    gen_file('obj_degenerate_faces.obj', 'obj', 'OBJ degenerate and duplicate faces', b'v 0 0 0\nv 10 0 0\nv 0 10 0\nf 1 2 3\nf 1 2 3\nf 1 1 2\n')

    gen_file('amf_plain.amf', 'amf', 'plain AMF', amf_xml())
    gen_file('amf_several_objects.amf', 'amf', 'AMF with several objects', amf_xml(objects=[{'id': 1, 'name': 'a', 'tris': tetra}, {'id': 2, 'name': 'b', 'tris': cube}, {'id': 3, 'name': 'c', 'tris': tetra}]))
    gen_file('amf_inch.amf', 'amf', 'AMF inch units', amf_xml(unit='inch'))
    gen_file('amf_metre.amf', 'amf', 'AMF metre units', amf_xml(unit='meter'))
    gen_file('amf_constellation.amf', 'amf', 'AMF constellation instances', amf_xml(objects=[{'id': 1, 'name': 'a', 'tris': tetra}, {'id': 2, 'name': 'b', 'tris': cube}], constellation=True))
    amfz = root / 'corpus/generated/amf_zipped.amf'
    with zipfile.ZipFile(amfz, 'w', zipfile.ZIP_DEFLATED) as z:
        z.writestr('model.amf', amf_xml())
    add(amfz, 'amf', 'generated', 'zipped AMF container')

    # 3MF variants
    def m3(name, group, desc, model, **kw):
        p = corpus / 'generated' / name
        write_3mf(p, model, **kw)
        add(p, group, 'generated', desc)

    simple_obj = mesh_obj(1, tetra, 'cube')
    simple_build = '<build><item objectid="1"/></build>'
    m3('3mf_prusaslicer_style.3mf', '3mf', 'PrusaSlicer-style metadata', model_xml(simple_obj, simple_build), app='PrusaSlicer-2.7.0')
    m3('3mf_cura_style.3mf', '3mf', 'Cura-style metadata', model_xml(simple_obj, simple_build), app='Cura_5.6.0')
    m3('3mf_3dbuilder_style.3mf', '3mf', '3D Builder-style metadata', model_xml(simple_obj, simple_build), app='Microsoft 3D Builder')
    nested = mesh_obj(1, tetra, 'leaf') + f'<object id="2" name="comp" type="model"><components><component objectid="1"/></components></object><object id="3" name="outer" type="model"><components><component objectid="2"/></components></object>'
    m3('3mf_components_nested.3mf', '3mf', 'components inside components', model_xml(nested, '<build><item objectid="3"/></build>'))
    m3('3mf_build_transform_mirror_scale.3mf', '3mf', 'build transform with mirror and scale', model_xml(simple_obj, '<build><item objectid="1" transform="-1 0 0 0 1 0 0 0 2 10 20 0"/></build>'))
    m3('3mf_units_inch.3mf', '3mf', '3MF inch units', model_xml(simple_obj, simple_build, unit='inch'))
    m3('3mf_units_meter.3mf', '3mf', '3MF meter units', model_xml(simple_obj, simple_build, unit='meter'))
    m3('3mf_object_type_support.3mf', '3mf', '3MF object type support', model_xml(mesh_obj(1, tetra, 'support', 'support'), '<build><item objectid="1"/></build>'))
    m3('3mf_object_type_other.3mf', '3mf', '3MF object type other', model_xml(mesh_obj(1, tetra, 'other', 'other'), '<build><item objectid="1"/></build>'))
    m3('3mf_missing_build.3mf', '3mf', '3MF without build section', model_xml(simple_obj, ''))
    m3('3mf_second_model_resources.3mf', '3mf', '3MF resources in a second model file', model_xml(simple_obj, simple_build), second_model=model_xml(mesh_obj(7, cube, 'second'), '<build><item objectid="7"/></build>'), relationships='<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/other.model" Id="rel-2" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>')
    m3('3mf_unknown_namespace.3mf', '3mf', '3MF unknown namespace element and attribute', model_xml(simple_obj, simple_build, extra_ns=' xmlns:foo="urn:example:foo"', extra_attr=' foo:flag="1"').replace(b'<resources>', b'<resources><foo:thing foo:x="y"/>'))
    m3('3mf_requiredextensions.3mf', '3mf', '3MF requiredextensions', model_xml(simple_obj, simple_build, extra_ns=' xmlns:foo="urn:example:foo"', extra_attr=' requiredextensions="foo"').replace(b'<resources>', b'<resources><foo:thing/>'))
    m3('3mf_unicode_name.3mf', '3mf', '3MF object name with Unicode', model_xml(mesh_obj(1, tetra, 'Modèle 模型 😀'), simple_build))
    m3('3mf_empty_name.3mf', '3mf', '3MF object with empty name', model_xml(mesh_obj(1, tetra, ''), simple_build))

    # STEP variants from existing source samples
    cube_step = (ROOT / 'tests/parity/export-stl-direct/cube.step').read_text()
    utf8_step = (ROOT / 'OrcaSlicer/tests/data/utf8_part_names.step').read_text()
    gen_file('step_one_solid.step', 'step', 'one solid STEP', cube_step.encode())
    gen_file('step_several_solids.step', 'step', 'three solids STEP', utf8_step.encode())
    gen_file('step_unicode_names.step', 'step', 'STEP with Unicode product names', utf8_step.encode())
    # assembly wrapper: append a product/assembly usage around the first shape representation
    assembly = cube_step.replace("ENDSEC;\nEND-ISO-10303-21;", "")
    # simplest assembly-style variant with an extra next-assembly occurrence referencing existing product
    assembly = cube_step.replace(
        "ENDSEC;\nEND-ISO-10303-21;",
        "#2000 = PRODUCT('Assembly','Assembly','',(#8));\n"
        "#2001 = PRODUCT_DEFINITION_FORMATION('','',#2000);\n"
        "#2002 = PRODUCT_DEFINITION('design','',#2001,#9);\n"
        "#2003 = PRODUCT_DEFINITION_SHAPE('','',#2002);\n"
        "#2004 = NEXT_ASSEMBLY_USAGE_OCCURRENCE('1','','',#2002,#5,$);\n"
        "#2005 = SHAPE_DEFINITION_REPRESENTATION(#2003,#10);\n"
        "ENDSEC;\nEND-ISO-10303-21;")
    gen_file('step_assembly_placements.step', 'step', 'STEP assembly usage occurrence', assembly.encode())
    colour = cube_step.replace(
        "ENDSEC;\nEND-ISO-10303-21;",
        "#2010 = COLOUR_RGB('red',1.0,0.0,0.0);\n"
        "#2011 = FILL_AREA_STYLE_COLOUR('',#2010);\n"
        "#2012 = FILL_AREA_STYLE('',(#2011));\n"
        "#2013 = SURFACE_STYLE_FILL_AREA(#2012);\n"
        "#2014 = SURFACE_SIDE_STYLE('',(#2013));\n"
        "#2015 = SURFACE_STYLE_USAGE(.BOTH.,#2014);\n"
        "#2016 = PRESENTATION_STYLE_ASSIGNMENT((#2015));\n"
        "#2017 = STYLED_ITEM('',(#2016),#15);\n"
        "ENDSEC;\nEND-ISO-10303-21;")
    gen_file('step_colours.step', 'step', 'STEP with surface colour style', colour.encode())
    inch = cube_step.replace("#122 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );",
                             "#122 = ( CONVERSION_BASED_UNIT('INCH',#2020) LENGTH_UNIT() NAMED_UNIT(#2020) );\n#2020 = LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#2021);\n#2021 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );")
    gen_file('step_inch.step', 'step', 'STEP with inch length unit', inch.encode())

    # ZIP variants
    raw_zip(corpus / 'generated/zip_several.zip', [
        (b'cube10.stl', binary_stl(tetra, b'zip'), False),
        (b'tetra.obj', obj_cube().encode(), False),
        (b'model.amf', amf_xml(), False),
        (b'simple.3mf', (lambda p: (write_3mf(p, model_xml(simple_obj, simple_build)), p.read_bytes())[1])(corpus / 'generated/.tmp_zip_simple.3mf'), False),
    ])
    (corpus / 'generated/.tmp_zip_simple.3mf').unlink()
    add(corpus / 'generated/zip_several.zip', 'zip', 'generated', 'ZIP with STL OBJ AMF 3MF')
    raw_zip(corpus / 'generated/zip_folders.zip', [
        (b'folder/a.stl', binary_stl(tetra, b'folder'), False),
        (b'folder/sub/b.obj', obj_cube().encode(), False),
    ])
    add(corpus / 'generated/zip_folders.zip', 'zip', 'generated', 'ZIP with folders')
    raw_zip(corpus / 'generated/zip_umlaut_utf8.zip', [('äöü.stl'.encode('utf-8'), binary_stl(tetra, b'umlaut'), True)])
    add(corpus / 'generated/zip_umlaut_utf8.zip', 'zip', 'generated', 'ZIP with UTF-8 umlaut filename')
    raw_zip(corpus / 'generated/zip_umlaut_cp437.zip', [('äöü.stl'.encode('cp437'), binary_stl(tetra, b'umlaut'), False)])
    add(corpus / 'generated/zip_umlaut_cp437.zip', 'zip', 'generated', 'ZIP with CP437 umlaut filename')
    raw_zip(corpus / 'generated/zip_chinese_utf8.zip', [('模型.stl'.encode('utf-8'), binary_stl(tetra, b'chinese'), True)])
    add(corpus / 'generated/zip_chinese_utf8.zip', 'zip', 'generated', 'ZIP with UTF-8 Chinese filename')
    raw_zip(corpus / 'generated/zip_chinese_gbk.zip', [('模型.stl'.encode('gbk'), binary_stl(tetra, b'chinese'), False)])
    add(corpus / 'generated/zip_chinese_gbk.zip', 'zip', 'generated', 'ZIP with GBK Chinese filename')

    (root / 'manifest.json').write_text(json.dumps({'seed': SEED, 'files': manifest}, indent=2))
    print('files', len(manifest))


def face_property_fixture(path):
    # Small 3MF for the export parity test: one valid property with area,
    # eNormal 0, and the invalid word "normal" (both left out by upstream).
    values = ['1 12.5', '0', 'normal']
    verts = [(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (0.0, 10.0, 0.0), (0.0, 0.0, 10.0)]
    faces = [(0, 2, 1), (0, 1, 3), (1, 2, 3)]
    vs = ''.join(f'<vertex x="{x}" y="{y}" z="{z}"/>' for x, y, z in verts)
    ts = ''.join(f'<triangle v1="{a}" v2="{b}" v3="{c}" face_property="{prop}"/>' for (a, b, c), prop in zip(faces, values))
    model = ('<?xml version="1.0" encoding="UTF-8"?>\n'
             '<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">'
             f'<resources><object id="1" name="face-property" type="model"><mesh><vertices>{vs}</vertices><triangles>{ts}</triangles></mesh></object></resources>'
             '<build><item objectid="1"/></build></model>\n').encode()
    write_3mf(path, model)
    return path


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('--out', default=str(Path.home() / 'ares-evidence/w43/todo821'))
    ap.add_argument('--face-fixture', default=None)
    args = ap.parse_args()
    if args.face_fixture:
        p = face_property_fixture(Path(args.face_fixture))
        print('fixture', p)
    else:
        gen(Path(args.out))
