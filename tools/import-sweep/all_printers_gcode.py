#!/usr/bin/env python3
"""TODO 835: slice one mixed-feature model with every catalog printer."""
import argparse
import concurrent.futures
import hashlib
import json
import os
import random
import re
import shutil
import struct
import subprocess
import sys
import threading
import time
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HOME = Path.home()
EVIDENCE = HOME / 'ares-evidence/w43/todo835'
CONFIG_ROOT = HOME / 'ares-evidence/w43/todo809/window-case-i-final4'
ARES = Path(os.environ.get('ARES_BIN', str(ROOT / 'target/release/ares')))
SEEDED = HOME / 'ares-coord/gcroots/orca-seed-launcher-255'
REPLAY = HOME / 'ares-coord/gcroots/orca-seed-replay-qhull8-255/bin/orca-slicer'
TMP = Path('/tmp/w43-835')
SEED = 20270103
GL_LINES = {
    'error_code 65550, description: Failed to detect any supported platform',
    'glfwInit return error, Error code: 65550, Error: Failed to detect any supported platform',
    'OpenGL context unavailable; skip thumbnail generating',
}


# ---- model geometry: 20x20x3 base, hollow tower, two overhangs, bridge ----

def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0])


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def add_convex(verts, faces, tris, all_verts):
    """Add a convex shell, orienting every face away from its centroid."""
    base = len(all_verts)
    all_verts.extend(verts)
    cx = sum(v[0] for v in verts) / len(verts)
    cy = sum(v[1] for v in verts) / len(verts)
    cz = sum(v[2] for v in verts) / len(verts)
    for face in faces:
        pts = [verts[i] for i in face]
        fc = (sum(p[0] for p in pts) / len(pts),
              sum(p[1] for p in pts) / len(pts),
              sum(p[2] for p in pts) / len(pts))
        n = cross(sub(pts[1], pts[0]), sub(pts[2], pts[0]))
        idx = list(face)
        if dot(n, (fc[0] - cx, fc[1] - cy, fc[2] - cz)) < 0:
            idx.reverse()
        for i in range(1, len(idx) - 1):
            tris.append((base + idx[0], base + idx[i], base + idx[i + 1]))


def add_box(verts, faces, tris, x0, x1, y0, y1, z0, z1):
    vs = [(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0),
          (x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]
    fs = [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
    add_convex(vs, fs, tris, verts)


def add_xz_prism(verts, faces, tris, xz, y0, y1):
    vs = [(x, y0, z) for x, z in xz] + [(x, y1, z) for x, z in xz]
    fs = [(0, 1, 2), (3, 4, 5), (0, 1, 4, 3), (1, 2, 5, 4), (2, 0, 3, 5)]
    add_convex(vs, fs, tris, verts)


def add_hollow_tower(verts, tris, z0=3.0, z1=12.0):
    """Square 8x8 tube with a 4x4 through hole, open top to bottom (sits on base)."""
    outer = [(-4.0, -4.0), (4.0, -4.0), (4.0, 4.0), (-4.0, 4.0)]
    inner = [(-2.0, -2.0), (2.0, -2.0), (2.0, 2.0), (-2.0, 2.0)]
    base = len(verts)
    for pts, z in ((outer, z0), (inner, z0), (outer, z1), (inner, z1)):
        verts.extend((x, y, z) for x, y in pts)
    ob, ib, ot, it = base, base + 4, base + 8, base + 12
    faces = []
    for i in range(4):
        j = (i + 1) % 4
        faces.append((ob + i, ob + j, ot + j, ot + i))   # outer side, outward
        faces.append((ib + i, it + i, it + j, ib + j))   # inner side, into hole
        faces.append((ot + i, ot + j, it + j, it + i))   # top ring, +Z
        faces.append((ob + i, ib + i, ib + j, ob + j))   # bottom ring, -Z
    for face in faces:
        for i in range(1, len(face) - 1):
            tris.append((face[0], face[i], face[i + 1]))


def build_mesh():
    verts = []
    tris = []
    add_box(verts, None, tris, -10.0, 10.0, -10.0, 10.0, 0.0, 3.0)
    add_hollow_tower(verts, tris)
    # 45 degree overhang: triangular prism on +X side, z 6..9, x 4..7
    add_xz_prism(verts, None, tris, [(4.0, 6.0), (7.0, 9.0), (4.0, 9.0)], -2.0, 2.0)
    # 60 degree overhang: triangular prism on -X side, z 6..9.5, x -6..-4
    add_xz_prism(verts, None, tris, [(-4.0, 6.0), (-4.0, 9.5), (-6.0, 9.5)], -2.0, 2.0)
    # 12 mm bridge: two pillars at x[-8,-6] and [6,8], beam x[-8,8], gap 12 mm
    add_box(verts, None, tris, -8.0, -6.0, 5.0, 8.0, 3.0, 7.0)
    add_box(verts, None, tris, 6.0, 8.0, 5.0, 8.0, 3.0, 7.0)
    add_box(verts, None, tris, -8.0, 8.0, 5.0, 8.0, 7.0, 8.0)
    return verts, tris


MESH = build_mesh()
NUM_RE = re.compile(r'(-?\d+(?:\.\d+)?)x(-?\d+(?:\.\d+)?)')


def bed_center(config):
    area = config.get('printable_area')
    if isinstance(area, list):
        text = ' '.join(str(x) for x in area)
    else:
        text = str(area or '')
    pts = [(float(a), float(b)) for a, b in NUM_RE.findall(text)]
    if not pts:
        return 110.0, 110.0
    xs = [p[0] for p in pts]
    ys = [p[1] for p in pts]
    return (min(xs) + max(xs)) / 2.0, (min(ys) + max(ys)) / 2.0


def fmt(v):
    return f'{v:.9g}'


def make_project(config_path, output_path):
    raw = config_path.read_text(encoding='utf-8-sig')
    cfg = json.loads(raw)
    cx, cy = bed_center(cfg)
    verts, tris = MESH
    vertex_xml = ''.join(f'<vertex x="{fmt(x)}" y="{fmt(y)}" z="{fmt(z)}"/>' for x, y, z in verts)
    tri_xml = ''.join(f'<triangle v1="{a}" v2="{b}" v3="{c}"/>' for a, b, c in tris)
    sub = ('<?xml version="1.0" encoding="UTF-8"?>\n'
           '<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" '
           'xmlns:BambuStudio="http://schemas.bambulab.com/package/2021" '
           'xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" requiredextensions="p">\n'
           ' <metadata name="BambuStudio:3mfVersion">1</metadata>\n <resources>\n'
           '  <object id="1" p:UUID="00010000-81cb-4c03-9d28-80fed5dfa1dc" type="model">\n   <mesh>\n'
           f'    <vertices>{vertex_xml}</vertices>\n    <triangles>{tri_xml}</triangles>\n'
           '   </mesh>\n  </object>\n </resources>\n</model>\n')
    main = ('<?xml version="1.0" encoding="UTF-8"?>\n'
            '<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" '
            'xmlns:BambuStudio="http://schemas.bambulab.com/package/2021" '
            'xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" requiredextensions="p">\n'
            ' <metadata name="Application">BambuStudio-02.08.01.55</metadata>\n'
            ' <metadata name="OrcaSlicer">2.5.5</metadata>\n'
            ' <metadata name="BambuStudio:3mfVersion">1</metadata>\n'
            ' <metadata name="CreationDate"></metadata>\n <metadata name="ModificationDate"></metadata>\n'
            ' <resources>\n  <object id="2" p:UUID="00000001-61cb-4c03-9d28-80fed5dfa1dc" type="model">\n'
            '   <components>\n    <component p:path="/3D/Objects/model_1.model" objectid="1" '
            'p:UUID="00010000-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>\n'
            '   </components>\n  </object>\n </resources>\n <build p:UUID="2c7c17d8-22b5-4d84-8835-1976022ea369">\n'
            f'  <item objectid="2" p:UUID="00000002-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 {fmt(cx)} {fmt(cy)} 0" printable="1"/>\n'
            ' </build>\n</model>\n')
    model_settings = ('<?xml version="1.0" encoding="UTF-8"?>\n<config>\n'
                      '  <object id="2" auto_drop="1">\n    <metadata key="name" value="printer-model"/>\n'
                      '    <part id="1" subtype="normal_part">\n      <metadata key="name" value="printer-model"/>\n'
                      '      <metadata key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"/>\n'
                      '      <mesh_stat edges_fixed="0" degenerate_facets="0" facets_removed="0" facets_reversed="0" backwards_edges="0"/>\n'
                      '    </part>\n  </object>\n  <plate>\n    <metadata key="plater_id" value="1"/>\n'
                      '    <metadata key="plater_name" value=""/>\n    <metadata key="locked" value="false"/>\n'
                      '    <metadata key="filament_map_mode" value="Auto For Flush"/>\n    <model_instance>\n'
                      '      <metadata key="object_id" value="2"/>\n      <metadata key="instance_id" value="0"/>\n'
                      '      <metadata key="identify_id" value="1"/>\n    </model_instance>\n  </plate>\n  <assemble>\n  </assemble>\n</config>\n')
    content_types = ('<?xml version="1.0" encoding="UTF-8"?>\n'
                     '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">\n'
                     ' <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>\n'
                     ' <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>\n'
                     ' <Default Extension="png" ContentType="image/png"/>\n'
                     ' <Default Extension="json" ContentType="application/json"/>\n</Types>')
    root_rels = ('<?xml version="1.0" encoding="UTF-8"?>\n'
                 '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">\n'
                 ' <Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>\n'
                 '</Relationships>')
    model_rels = ('<?xml version="1.0" encoding="UTF-8"?>\n'
                  '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">\n'
                  ' <Relationship Target="/3D/Objects/model_1.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>\n'
                  '</Relationships>')
    slice_info = ('<?xml version="1.0" encoding="UTF-8"?>\n<config>\n  <header>\n'
                  '    <header_item key="X-BBL-Client-Type" value="slicer"/>\n'
                  '    <header_item key="X-BBL-Client-Version" value="02.08.01.55"/>\n'
                  '    <header_item key="OrcaSlicer-Version" value="2.5.5"/>\n  </header>\n</config>')
    with zipfile.ZipFile(output_path, 'w', zipfile.ZIP_DEFLATED) as z:
        z.writestr('[Content_Types].xml', content_types)
        z.writestr('_rels/.rels', root_rels)
        z.writestr('3D/3dmodel.model', main)
        z.writestr('3D/_rels/3dmodel.model.rels', model_rels)
        z.writestr('3D/Objects/model_1.model', sub)
        z.writestr('Metadata/project_settings.config', raw)
        z.writestr('Metadata/model_settings.config', model_settings)
        z.writestr('Metadata/slice_info.config', slice_info)
        z.writestr('Metadata/filament_sequence.json', '{"plate_1":{"nozzle_sequence":[],"optimal_assignment":[],"sequence":[]}}')


# ---- execution and comparison ----

def base_env(cpu):
    env = dict(os.environ)
    for key in ('DISPLAY', 'WAYLAND_DISPLAY', 'LD_LIBRARY_PATH', 'ORCA_JOB_APPDIR',
                'ORCA_REPLAY_BIN', 'ORCA_REPLAY_SEED', 'ORCA_REPLAY_CPU',
                'ARES_ORCA_BIN', 'ARES_ORCA_NATIVE_BIN', 'ARES_ORCA_RESOURCES_DIR',
                'ORCA_APPDIR', 'ORCA_250_APPDIR', 'ORCA_LIB_CACHE', 'ORCA_SLICER_DIR'):
        env.pop(key, None)
    env['LC_ALL'] = 'C'
    env['RAYON_NUM_THREADS'] = '1'
    return env


def run_side(binary, work, cpu, native, timeout=120):
    cwd = work / ('native' if native else 'ares')
    out = cwd / 'out'
    env = base_env(cpu)
    if native:
        env['ORCA_JOB_APPDIR'] = str(HOME / 'ares-coord/jobs255' / f'w43-835-{cpu}')
        env['ORCA_REPLAY_BIN'] = str(REPLAY)
        env['ORCA_REPLAY_SEED'] = '0'
        env['ORCA_REPLAY_CPU'] = str(cpu)
    cmd = ['taskset', '-c', str(cpu), 'nice', '-n', '10', str(binary),
           '--slice', '0', '--outputdir', 'out', 'project.3mf']
    t0 = time.monotonic()
    try:
        p = subprocess.run(cmd, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout)
        rc, stdout, stderr, timed = p.returncode, p.stdout, p.stderr, False
    except subprocess.TimeoutExpired as e:
        rc, stdout, stderr, timed = None, e.stdout or b'', e.stderr or b'', True
    gcodes = {}
    if out.exists():
        for fp in sorted(out.rglob('*.gcode')):
            gcodes[fp.relative_to(cwd).as_posix()] = fp.read_bytes()
    return {'rc': rc, 'timed_out': timed, 'seconds': round(time.monotonic() - t0, 2),
            'stdout': stdout.decode('utf-8', 'replace'), 'stderr': stderr.decode('utf-8', 'replace'),
            'gcodes': gcodes, 'cwd': str(cwd)}


def norm_gcode(data):
    return [line for line in data.decode('utf-8', 'replace').splitlines()
            if not line.startswith('; generated by ')]


def norm_msg(text, cwd):
    text = text.replace(cwd, '<CWD>')
    text = re.sub(r'(?i)[^\s]*?(?:[\\/]resources[\\/]|[\\/]share[\\/]OrcaSlicer[\\/])[^\s]*', '<RES>', text)
    text = re.sub(r'(?i)[^\s]*?[\\/]orcaslicer_[0-9]+[^\s]*', '<RES>', text)
    text = re.sub(r'0x[0-9a-fA-F]+', '0xADDR', text)
    text = re.sub(r'\d{4}-\d{2}-\d{2}[ T]\d{2}:\d{2}:\d{2}(?:\.\d+)?|\b\d{2}:\d{2}:\d{2}(?:\.\d+)?\b', '<TIME>', text)
    return [line for line in text.splitlines() if line not in GL_LINES]


def first_diff(a, b):
    n = max(len(a), len(b))
    for i in range(n):
        x = a[i] if i < len(a) else '<missing>'
        y = b[i] if i < len(b) else '<missing>'
        if x != y:
            return i + 1, x[:240], y[:240]
    return None


def compare_sides(native, ares):
    n_ok = native['rc'] == 0 and bool(native['gcodes'])
    a_ok = ares['rc'] == 0 and bool(ares['gcodes'])
    res = {'native_rc': native['rc'], 'ares_rc': ares['rc'],
           'native_seconds': native['seconds'], 'ares_seconds': ares['seconds']}
    if native['timed_out'] or ares['timed_out']:
        res['status'] = 'refused_differently' if not (n_ok and a_ok) else 'different'
        res['kind'] = 'timeout'
        res['detail'] = [f'timeout native={native["timed_out"]} ares={ares["timed_out"]}']
        return res
    if n_ok and a_ok:
        ng = native['gcodes']; ag = ares['gcodes']
        res['native_gcode_sha256'] = {k: hashlib.sha256(v).hexdigest() for k, v in ng.items()}
        res['ares_gcode_sha256'] = {k: hashlib.sha256(v).hexdigest() for k, v in ag.items()}
        if sorted(ng) != sorted(ag):
            res['status'] = 'different'; res['kind'] = 'gcode_files'
            res['detail'] = [f'gcode files native={sorted(ng)} ares={sorted(ag)}']
            return res
        diffs = []
        for name in sorted(ng):
            nl, al = norm_gcode(ng[name]), norm_gcode(ag[name])
            d = first_diff(nl, al)
            if d:
                diffs.append({'file': name, 'line': d[0], 'native': d[1], 'ares': d[2]})
        if diffs:
            res['status'] = 'different'; res['kind'] = 'gcode'
            res['detail'] = diffs
            res['first_diff'] = diffs[0]
        else:
            res['status'] = 'equal'; res['kind'] = 'gcode_equal'
        return res
    if not n_ok and not a_ok:
        diffs = []
        for stream in ('stdout', 'stderr'):
            nl = norm_msg(native[stream], native['cwd'])
            al = norm_msg(ares[stream], ares['cwd'])
            d = first_diff(nl, al)
            if d:
                diffs.append({'stream': stream, 'line': d[0], 'native': d[1], 'ares': d[2]})
        res['native_message'] = '\n'.join(norm_msg(native['stderr'], native['cwd']) + norm_msg(native['stdout'], native['cwd']))[:1000]
        res['ares_message'] = '\n'.join(norm_msg(ares['stderr'], ares['cwd']) + norm_msg(ares['stdout'], ares['cwd']))[:1000]
        if native['rc'] == ares['rc'] and not diffs:
            res['status'] = 'refused_alike'; res['kind'] = 'refused_same'
        elif native['rc'] < 0 and ares['rc'] > 0:
            res['status'] = 'original_crashes'; res['kind'] = 'original_crash'
            diffs.insert(0, {'stream': 'exit', 'line': 0, 'native': str(native['rc']), 'ares': str(ares['rc'])})
        else:
            res['status'] = 'refused_differently'; res['kind'] = 'refused_diff'
            if native['rc'] != ares['rc']:
                diffs.insert(0, {'stream': 'exit', 'line': 0, 'native': str(native['rc']), 'ares': str(ares['rc'])})
        res['detail'] = diffs
        return res
    # One succeeds, the other refuses.
    res['status'] = 'different'; res['kind'] = 'one_refused'
    detail = [f'native_ok={n_ok} ares_ok={a_ok} rc native={native["rc"]} ares={ares["rc"]}']
    for side, x, ok in (('native', native, n_ok), ('ares', ares, a_ok)):
        if not ok:
            msg = norm_msg(x['stderr'], x['cwd']) + norm_msg(x['stdout'], x['cwd'])
            detail.append(f'{side} message: ' + ' | '.join(msg[:3])[:500])
    res['detail'] = detail
    res['native_message'] = '\n'.join(norm_msg(native['stderr'], native['cwd']))[:1000]
    res['ares_message'] = '\n'.join(norm_msg(ares['stderr'], ares['cwd']))[:1000]
    return res


def load_rows():
    rows = []
    for i in range(4):
        p = CONFIG_ROOT / f'ares_{i}' / 'ares.jsonl'
        for line in p.read_text().splitlines():
            if line.strip():
                rows.append(json.loads(line))
    rows.sort(key=lambda r: (r['vendor'], r['machine']))
    random.Random(SEED).shuffle(rows)
    return rows


def process(row, index, outdir):
    vendor, machine = row['vendor'], row['machine']
    slug = re.sub(r'[^A-Za-z0-9_.-]', '_', f'{vendor}_{machine}')
    work = TMP / f'c{index:04d}'
    shutil.rmtree(work, ignore_errors=True)
    (work / 'native').mkdir(parents=True)
    (work / 'ares').mkdir(parents=True)
    result = {'order': index, 'vendor': vendor, 'machine': machine,
              'process': row.get('process'), 'filaments': row.get('filaments'), 'config': row.get('config'),
              'slug': slug}
    cpu = index % 4
    try:
        project = work / 'project.3mf'
        make_project(Path(row['config']), project)
        shutil.copyfile(project, work / 'native' / 'project.3mf')
        shutil.copyfile(project, work / 'ares' / 'project.3mf')
        native = run_side(SEEDED, work, cpu, True)
        ares = run_side(ARES, work, cpu, False)
        result.update(compare_sides(native, ares))
        return result
    finally:
        shutil.rmtree(work, ignore_errors=True)


def check_ares_resources():
    profiles = ARES.parent.parent / 'resources' / 'profiles'
    if not profiles.is_dir():
        sys.exit(f'{ARES} has no resources beside it: expected folder {profiles}')


def main():
    check_ares_resources()
    ap = argparse.ArgumentParser()
    ap.add_argument('--out', default=str(EVIDENCE))
    ap.add_argument('--limit', type=int, default=None)
    ap.add_argument('--filter', default=None)
    ap.add_argument('--fresh', action='store_true')
    args = ap.parse_args()
    outdir = Path(args.out)
    outdir.mkdir(parents=True, exist_ok=True)
    TMP.mkdir(parents=True, exist_ok=True)
    rows = load_rows()
    results_path = outdir / 'results.jsonl'
    if args.fresh:
        results_path.unlink(missing_ok=True)
    done = set()
    if results_path.exists():
        for line in results_path.read_text().splitlines():
            if line.strip():
                r = json.loads(line)
                done.add((r['vendor'], r['machine']))
    todo = []
    for index, row in enumerate(rows):
        key = (row['vendor'], row['machine'])
        if key in done:
            continue
        if args.filter and args.filter not in f"{row['vendor']}/{row['machine']}":
            continue
        todo.append((index, row))
    if args.limit is not None:
        todo = todo[:args.limit]
    print('rows', len(rows), 'done', len(done), 'todo', len(todo), flush=True)
    lock = threading.Lock()
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as ex:
        futs = {ex.submit(process, row, index, outdir): row for index, row in todo}
        for n, fut in enumerate(concurrent.futures.as_completed(futs), 1):
            row = futs[fut]
            try:
                res = fut.result()
                with lock:
                    with open(results_path, 'a') as f:
                        f.write(json.dumps(res) + '\n')
                        f.flush()
                first = (res.get('detail') or [{}])[0]
                print(f"{n}/{len(todo)} {res.get('status')} {row['vendor']}/{row['machine']} {first if isinstance(first,str) else str(first)[:180]}", flush=True)
            except Exception as e:
                import traceback
                traceback.print_exc()
                with lock:
                    with open(results_path, 'a') as f:
                        f.write(json.dumps({'vendor': row['vendor'], 'machine': row['machine'],
                                            'status': 'harness_error', 'error': str(e)}) + '\n')
                        f.flush()
                print('ERROR', row['vendor'], row['machine'], e, flush=True)


if __name__ == '__main__':
    main()
