#!/usr/bin/env python3
"""TODO 841: random settings on real printers and real models."""
import argparse
import collections
import concurrent.futures
import hashlib
import json
import os
import random
import re
import resource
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
WORKSPACE = Path('/workspace')
EVIDENCE = WORKSPACE / 'ares-evidence/w43/todo861'
CASES = EVIDENCE / 'cases'
CONFIG_ROOT = WORKSPACE / 'ares-evidence/w43/todo809/window-case-i-final4'
PROFILES = WORKSPACE / 'ares-coord/orca-source-255/resources/profiles'
HANDY = WORKSPACE / 'ares-coord/orca-source-255/resources/handy_models'
ARES = Path(os.environ.get('ARES_BIN', str(ROOT / 'target/release/ares')))
SEEDED = WORKSPACE / 'ares-coord/gcroots/orca-seed-launcher-255'
REPLAY = WORKSPACE / 'ares-coord/gcroots/orca-seed-replay-qhull8-255/bin/orca-slicer'
TMP = Path('/tmp/w43-861')
SEED = 20270105
MODEL_SEED = 20270106
COUNT = 600
DEFS = ROOT / 'crates/ares-core/src/options/registry/definitions'
MODELS = ['mixed', 'OrcaCube_v2', 'thin_wall', 'overhang_wedge', 'two_part_modifier']
REAL_DRCS = {
    'OrcaCube_v2': 'OrcaCube_v2.drc',
}
sys.path.insert(0, str(Path(__file__).resolve().parent))
import all_printers_gcode as base

GL_LINES = base.GL_LINES
EXCLUDE_SUBSTR = [
    'host', 'account', 'network', 'printhost', 'api', 'token', 'password',
    'user', 'cloud', 'moonraker', 'octoprint', 'klipper', 'serial', 'login',
    'auth', 'url', 'post_processing', 'path', 'directory', 'filename',
    'thumbnails', 'cache', 'gcode_file', 'output', 'source_file', 'plugin',
    'printer_agent', 'wifi',
]
EXCLUDE_EXACT = {
    'type', 'name', 'from', 'instantiation', 'inherits', 'inherits_group',
    'different_settings_to_system', 'print_settings_id', 'printer_settings_id',
    'filament_settings_id', 'filament_ids', 'filament_self_index',
    'filament_extruder_variant', 'printer_extruder_id', 'printer_extruder_variant',
    'print_extruder_id', 'print_extruder_variant', 'default_filament_colour',
    'filament_colour_type', 'compatible_printers', 'compatible_printers_condition',
    'printer_model', 'printer_variant', 'bed_custom_model', 'bed_custom_texture',
    'pause_gcode', 'template_custom_gcode', 'enable_support', 'support_type',
    'support_style', 'enable_prime_tower', 'support_filament',
    'support_interface_filament', 'outer_wall_filament_id', 'inner_wall_filament_id',
    'sparse_infill_filament_id', 'internal_solid_filament_id',
    'top_surface_filament_id', 'bottom_surface_filament_id', 'filament_is_support',
}
SKIP_KINDS = {'Points', 'PointsGroups'}
SUPPORT_KEYS = ('enable_support', 'support_type', 'support_style')


def split_top(s, sep=','):
    parts = []
    cur = ''
    depth = 0
    in_str = False
    esc = False
    for c in s:
        if in_str:
            cur += c
            if esc:
                esc = False
            elif c == '\\':
                esc = True
            elif c == '"':
                in_str = False
        else:
            if c == '"':
                in_str = True
                cur += c
            elif c in '[({':
                depth += 1
                cur += c
            elif c in '])}':
                depth -= 1
                cur += c
            elif c == sep and depth == 0:
                parts.append(cur.strip())
                cur = ''
            else:
                cur += c
    if cur.strip():
        parts.append(cur.strip())
    return parts


def parse_options():
    meta = {}
    s = (DEFS / 'metadata.rs').read_text()
    s = s[s.index('pub(crate) const METADATA'):]
    for m in re.finditer(r'(meta|plain)\(', s):
        start = m.end()
        depth = 1
        i = start
        in_str = False
        esc = False
        while depth > 0:
            c = s[i]
            if in_str:
                if esc:
                    esc = False
                elif c == '\\':
                    esc = True
                elif c == '"':
                    in_str = False
            else:
                if c == '"':
                    in_str = True
                elif c == '(':
                    depth += 1
                elif c == ')':
                    depth -= 1
            i += 1
        parts = split_top(s[start:i - 1], ',')
        if not parts or not parts[0].startswith('"'):
            continue
        key = json.loads(parts[0])
        if m.group(1) == 'plain' and len(parts) >= 2:
            meta[key] = {'enum': [], 'min': None, 'max': None, 'nullable': parts[1] == 'true'}
        elif m.group(1) == 'meta' and len(parts) >= 5:
            en = [json.loads('"' + x + '"') for x in re.findall(r'"((?:[^"\\]|\\.)*)"', parts[1])]

            def num(x):
                return None if x == 'None' else float(x.replace('Some(', '').replace(')', ''))
            meta[key] = {'enum': en, 'min': num(parts[2]), 'max': num(parts[3]),
                         'nullable': parts[4] == 'true'}
    defs = {}
    for f in sorted((DEFS / 'table').glob('*.rs')):
        t = f.read_text()
        for m in re.finditer(r'definition!\(', t):
            start = m.end()
            depth = 1
            i = start
            in_str = False
            esc = False
            while depth > 0:
                c = t[i]
                if in_str:
                    if esc:
                        esc = False
                    elif c == '\\':
                        esc = True
                    elif c == '"':
                        in_str = False
                else:
                    if c == '"':
                        in_str = True
                    elif c == '(':
                        depth += 1
                    elif c == ')':
                        depth -= 1
                i += 1
            semi = split_top(t[start:i - 1], ';')
            if len(semi) != 2:
                continue
            head = split_top(semi[0], ',')
            tail = split_top(semi[1], ',')
            if len(head) < 3 or len(tail) < 3 or not head[0].startswith('"'):
                continue
            key = json.loads(head[0])
            kind = head[1]
            try:
                default = json.loads(head[2])
            except Exception:
                default = head[2]
            defs[key] = {'kind': kind, 'default': default, 'full': tail[0] == 'true',
                         'nil': tail[1] == 'true', 'wire': tail[2]}
    return {k: {**d, **meta[k], 'key': k} for k, d in defs.items() if k in meta}


def allowed(key, opt):
    if key in EXCLUDE_EXACT or opt['kind'] in SKIP_KINDS:
        return False
    low = key.lower()
    if any(x in low for x in EXCLUDE_SUBSTR):
        return False
    if low.endswith('_gcode') or (low.endswith('gcode') and opt['kind'] in ('String', 'Strings')):
        return False
    if opt['kind'] in ('String', 'Strings') and low not in ('filament_colour',):
        return False
    if opt['kind'] in ('Enum', 'Enums', 'EnumsNullable') and not opt['enum']:
        return False
    return True


# ---- filament preset catalog ----

class FilamentCatalog:
    def __init__(self):
        self._manifests = {}
        self._indices = {}
        self._resolved = {}
        self._choices = {}

    def _manifest(self, vendor):
        if vendor in self._manifests:
            return self._manifests[vendor]
        path = PROFILES / f'{vendor}.json'
        result = []
        if path.exists():
            try:
                man = json.loads(path.read_text(encoding='utf-8-sig'))
            except Exception:
                man = {}
            for entry in man.get('filament_list', []):
                rel = entry.get('sub_path')
                if not rel:
                    continue
                fp = PROFILES / vendor / rel
                if not fp.exists():
                    continue
                result.append((fp, entry.get('name')))
        self._manifests[vendor] = result
        return result

    def _index(self, vendor):
        if vendor in self._indices:
            return self._indices[vendor]
        by_name = {}
        by_stem = {}
        dirs = [PROFILES / vendor / 'filament']
        if vendor != 'OrcaFilamentLibrary':
            dirs.append(PROFILES / 'OrcaFilamentLibrary' / 'filament')
        for d in dirs:
            if not d.exists():
                continue
            for fp in d.rglob('*.json'):
                try:
                    data = json.loads(fp.read_text(encoding='utf-8-sig'))
                except Exception:
                    continue
                name = data.get('name') or fp.stem
                by_name[name] = fp
                by_stem[fp.stem] = fp
        self._indices[vendor] = (by_name, by_stem)
        return by_name, by_stem

    def _resolve(self, vendor, fp, stack=None):
        if fp in self._resolved:
            return self._resolved[fp]
        stack = stack or set()
        if fp in stack:
            return {}
        stack.add(fp)
        try:
            own = json.loads(fp.read_text(encoding='utf-8-sig'))
        except Exception:
            own = {}
        by_name, by_stem = self._index(vendor)
        merged = {}
        for field in ('include', 'inherits'):
            refs = own.get(field)
            if refs is None:
                continue
            if isinstance(refs, str):
                refs = [refs]
            for ref in refs:
                if not ref or ref == fp.stem:
                    continue
                base_fp = by_name.get(ref) or by_stem.get(ref)
                if base_fp is None or base_fp == fp:
                    continue
                merged.update(self._resolve(vendor, base_fp, stack))
        merged.update({k: v for k, v in own.items() if k not in ('include', 'inherits')})
        self._resolved[fp] = merged
        return merged

    @staticmethod
    def _type(data):
        t = data.get('filament_type')
        if isinstance(t, list):
            t = t[0] if t else ''
        if t is None:
            return ''
        t = str(t).strip()
        return '' if t.lower() in ('', 'nil', 'none') else t

    def _collect(self, vendor, library=False):
        out = []
        manifest = 'OrcaFilamentLibrary' if library else vendor
        for fp, entry_name in self._manifest(manifest):
            data = self._resolve(manifest, fp)
            raw = {}
            try:
                raw = json.loads(fp.read_text(encoding='utf-8-sig'))
            except Exception:
                pass
            if raw.get('instantiation') == 'false':
                continue
            if raw.get('from') not in ('system', 'User', 'user'):
                continue
            name = raw.get('name') or entry_name or fp.stem
            if str(name).startswith('fdm_'):
                continue
            typ = self._type(data)
            if not typ:
                continue
            out.append({'name': name, 'type': typ, 'path': str(fp)})
        return out

    def choices(self, vendor):
        if vendor in self._choices:
            return self._choices[vendor]
        own = self._collect(vendor, False)
        by_type = collections.defaultdict(list)
        for item in own:
            by_type[item['type']].append(item)
        if len(by_type) < 2:
            lib = self._collect(vendor, True)
            generic = [x for x in lib if x['name'].startswith('Generic ')]
            pool = generic if generic else lib
            by_type = collections.defaultdict(list)
            for item in pool:
                by_type[item['type']].append(item)
        result = {t: sorted(v, key=lambda x: x['name']) for t, v in sorted(by_type.items())}
        self._choices[vendor] = result
        return result


CATALOG = FilamentCatalog()


# ---- model mesh loading ----

def parse_stl(data):
    if len(data) >= 84:
        n = struct.unpack_from('<I', data, 80)[0]
        if len(data) == 84 + 50 * n:
            verts = []
            index = {}
            tris = []
            for i in range(n):
                vals = struct.unpack_from('<12f', data, 84 + i * 50)
                pts = [vals[3:6], vals[6:9], vals[9:12]]
                ids = []
                for p in pts:
                    key = tuple(round(float(x), 6) for x in p)
                    if key not in index:
                        index[key] = len(verts)
                        verts.append((float(p[0]), float(p[1]), float(p[2])))
                    ids.append(index[key])
                if len(set(ids)) == 3:
                    tris.append(tuple(ids))
            return verts, tris
    text = data.decode('utf-8', 'replace')
    raw = []
    for line in text.splitlines():
        s = line.strip()
        if s.startswith('vertex '):
            p = s.split()
            raw.append((float(p[1]), float(p[2]), float(p[3])))
    verts = []
    index = {}
    tris = []
    for i in range(0, len(raw) - 2, 3):
        ids = []
        for p in raw[i:i + 3]:
            key = tuple(round(x, 6) for x in p)
            if key not in index:
                index[key] = len(verts)
                verts.append(p)
            ids.append(index[key])
        if len(set(ids)) == 3:
            tris.append(tuple(ids))
    return verts, tris


def thin_wall_mesh():
    verts, tris = [], []
    base.add_box(verts, None, tris, -10.0, 10.0, -5.0, 5.0, 0.0, 2.0)
    base.add_box(verts, None, tris, -10.0, 10.0, -1.17, -0.83, 2.0, 14.0)
    base.add_box(verts, None, tris, -10.0, 10.0, 0.83, 1.17, 2.0, 14.0)
    return verts, tris


def overhang_wedge_mesh():
    verts, tris = [], []
    base.add_xz_prism(verts, None, tris,
                      [(-10.0, 0.0), (2.0, 0.0), (12.0, 10.0)],
                      -5.0, 5.0)
    return verts, tris


def two_part_modifier_mesh():
    parts = []
    for name, subtype, box, meta in [
        ('lower', 'normal_part', (-12.0, 12.0, -12.0, 12.0, 0.0, 4.0), {}),
        ('upper', 'normal_part', (-12.0, 12.0, -12.0, 12.0, 4.0, 10.0), {}),
        ('modifier', 'modifier_part', (-3.0, 3.0, -12.0, 12.0, 5.0, 10.0),
         {'sparse_infill_density': '0%', 'wall_loops': '2'}),
    ]:
        verts, tris = [], []
        base.add_box(verts, None, tris, *box)
        parts.append({'name': name, 'subtype': subtype, 'verts': verts, 'tris': tris,
                      'meta': meta})
    return {'parts': parts}


def decode_models():
    models = {
        'mixed': base.build_mesh(),
        'thin_wall': thin_wall_mesh(),
        'overhang_wedge': overhang_wedge_mesh(),
        'two_part_modifier': two_part_modifier_mesh(),
    }
    cache = EVIDENCE / 'models'
    cache.mkdir(parents=True, exist_ok=True)
    env = base.base_env(0)
    for name, drc in REAL_DRCS.items():
        out = cache / f'{name}.stl'
        if not out.exists():
            work = TMP / f'decode-{name}'
            shutil.rmtree(work, ignore_errors=True)
            work.mkdir(parents=True)
            src = HANDY / drc
            shutil.copyfile(src, work / drc)
            p = subprocess.run(['nice', '-n', '10', str(ARES), '--export-stl',
                                '--outputdir', 'out', drc], cwd=work, env=env,
                               stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            if p.returncode != 0:
                raise RuntimeError(f'decode {drc} rc={p.returncode}: {p.stderr[-300:]}')
            stls = list((work / 'out').rglob('*.stl'))
            if not stls:
                raise RuntimeError(f'decode {drc}: no STL')
            shutil.copyfile(stls[0], out)
            shutil.rmtree(work, ignore_errors=True)
        models[name] = parse_stl(out.read_bytes())
    return models


# ---- option mutation ----

def parse_number(tok):
    if not isinstance(tok, str):
        tok = str(tok)
    m = re.match(r'\s*([+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?)(%?)\s*$', tok)
    if not m:
        return None
    return float(m.group(1)), m.group(2)


def format_num(v, kind):
    low = kind.lower()
    if 'int' in low:
        return str(int(round(v)))
    s = f'{v:.3f}'.rstrip('0').rstrip('.')
    return s if s not in ('', '-0') else '0'


def flip_bool(tok):
    s = str(tok)
    if s == '0':
        return '1'
    if s == '1':
        return '0'
    if s.lower() == 'true':
        return 'false'
    if s.lower() == 'false':
        return 'true'
    return '1' if not s else '0'


def map_value(value, fn):
    if isinstance(value, list):
        return [fn(x) for x in value]
    return fn(value)


def option_domain(opt):
    kind = opt['kind']
    low = kind.lower()
    if low in ('bool', 'bools', 'boolsnullable'):
        return 'bool'
    if low in ('enum', 'enums', 'enumsnullable'):
        return 'enum'
    if low in ('float', 'floats', 'floatsnullable', 'int', 'ints', 'intsnullable',
               'percent', 'percents', 'percentsnullable', 'floatorpercent',
               'floatsorpercents'):
        return 'number'
    return None


def mutate(config, key, opt, spec):
    if key not in config:
        return False
    value = config[key]
    domain = option_domain(opt)
    if domain == 'bool':
        new = map_value(value, flip_bool)
    elif domain == 'enum':
        alt = spec['value']
        new = map_value(value, lambda x: alt)
    elif domain == 'number':
        factor = spec['factor']
        lo, hi = opt.get('min'), opt.get('max')

        def one(tok):
            parsed = parse_number(tok)
            if parsed is None:
                return tok
            num, suffix = parsed
            x = num * factor
            if lo is not None:
                x = max(x, float(lo))
            if hi is not None:
                x = min(x, float(hi))
            return format_num(x, opt['kind']) + suffix

        new = map_value(value, one)
    else:
        return False
    if new == value:
        if domain == 'number' and isinstance(spec.get('alt_factor'), (int, float)):
            alt = spec['alt_factor']
            if alt != spec['factor']:
                retry = dict(spec, factor=alt)
                retry.pop('alt_factor', None)
                return mutate(config, key, opt, retry)
        return False
    config[key] = new
    return True


# ---- project writing ----

XML_DECL = '<?xml version="1.0" encoding="UTF-8"?>\n'
MODEL_OPEN = ('<model unit="millimeter" xml:lang="en-US" '
              'xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" '
              'xmlns:BambuStudio="http://schemas.bambulab.com/package/2021" '
              'xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" '
              'requiredextensions="p">\n')
SUB_OPEN = ('<?xml version="1.0" encoding="UTF-8"?>\n' + MODEL_OPEN)
CONTENT_TYPES = ('<?xml version="1.0" encoding="UTF-8"?>\n'
                 '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">\n'
                 ' <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>\n'
                 ' <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>\n'
                 ' <Default Extension="png" ContentType="image/png"/>\n'
                 ' <Default Extension="json" ContentType="application/json"/>\n</Types>')
ROOT_RELS = ('<?xml version="1.0" encoding="UTF-8"?>\n'
             '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">\n'
             ' <Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>\n'
             '</Relationships>')
MODEL_RELS = ('<?xml version="1.0" encoding="UTF-8"?>\n'
              '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">\n'
              ' <Relationship Target="/3D/Objects/model_1.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>\n'
              '</Relationships>')
SLICE_INFO = ('<?xml version="1.0" encoding="UTF-8"?>\n<config>\n  <header>\n'
              '    <header_item key="X-BBL-Client-Type" value="slicer"/>\n'
              '    <header_item key="X-BBL-Client-Version" value="02.08.01.55"/>\n'
              '    <header_item key="OrcaSlicer-Version" value="2.5.5"/>\n  </header>\n</config>')
MODEL_SETTINGS = ('<?xml version="1.0" encoding="UTF-8"?>\n<config>\n'
                  '  <object id="2" auto_drop="1">\n    <metadata key="name" value="model"/>\n'
                  '    <part id="1" subtype="normal_part">\n      <metadata key="name" value="model"/>\n'
                  '      <metadata key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"/>\n'
                  '      <mesh_stat edges_fixed="0" degenerate_facets="0" facets_removed="0" facets_reversed="0" backwards_edges="0"/>\n'
                  '    </part>\n  </object>\n  <plate>\n    <metadata key="plater_id" value="1"/>\n'
                  '    <metadata key="plater_name" value=""/>\n    <metadata key="locked" value="false"/>\n'
                  '    <metadata key="filament_map_mode" value="Auto For Flush"/>\n    <model_instance>\n'
                  '      <metadata key="object_id" value="2"/>\n      <metadata key="instance_id" value="0"/>\n'
                  '      <metadata key="identify_id" value="1"/>\n    </model_instance>\n  </plate>\n  <assemble>\n  </assemble>\n</config>\n')


def project_bytes(config_bytes, verts, tris, cx, cy, name):
    vx = ''.join(f'<vertex x="{base.fmt(x)}" y="{base.fmt(y)}" z="{base.fmt(z)}"/>' for x, y, z in verts)
    tx = ''.join(f'<triangle v1="{a}" v2="{b}" v3="{c}"/>' for a, b, c in tris)
    sub = (SUB_OPEN + ' <metadata name="BambuStudio:3mfVersion">1</metadata>\n <resources>\n'
           '  <object id="1" p:UUID="00010000-81cb-4c03-9d28-80fed5dfa1dc" type="model">\n   <mesh>\n'
           f'    <vertices>{vx}</vertices>\n    <triangles>{tx}</triangles>\n'
           '   </mesh>\n  </object>\n </resources>\n</model>\n')
    main = (XML_DECL + MODEL_OPEN +
            ' <metadata name="Application">BambuStudio-02.08.01.55</metadata>\n'
            ' <metadata name="OrcaSlicer">2.5.5</metadata>\n'
            ' <metadata name="BambuStudio:3mfVersion">1</metadata>\n'
            ' <metadata name="CreationDate"></metadata>\n <metadata name="ModificationDate"></metadata>\n'
            ' <resources>\n  <object id="2" p:UUID="00000001-61cb-4c03-9d28-80fed5dfa1dc" type="model">\n'
            '   <components>\n    <component p:path="/3D/Objects/model_1.model" objectid="1" '
            'p:UUID="00010000-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>\n'
            '   </components>\n  </object>\n </resources>\n <build p:UUID="2c7c17d8-22b5-4d84-8835-1976022ea369">\n'
            f'  <item objectid="2" p:UUID="00000002-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 {base.fmt(cx)} {base.fmt(cy)} 0" printable="1"/>\n'
            ' </build>\n</model>\n')
    ms = MODEL_SETTINGS.replace('value="model"', f'value="{quick_name(name)}"')
    import io
    bio = io.BytesIO()
    with zipfile.ZipFile(bio, 'w', zipfile.ZIP_DEFLATED) as z:
        z.writestr('[Content_Types].xml', CONTENT_TYPES)
        z.writestr('_rels/.rels', ROOT_RELS)
        z.writestr('3D/3dmodel.model', main)
        z.writestr('3D/_rels/3dmodel.model.rels', MODEL_RELS)
        z.writestr('3D/Objects/model_1.model', sub)
        z.writestr('Metadata/project_settings.config', config_bytes)
        z.writestr('Metadata/model_settings.config', ms)
        z.writestr('Metadata/slice_info.config', SLICE_INFO)
        z.writestr('Metadata/filament_sequence.json', '{"plate_1":{"nozzle_sequence":[],"optimal_assignment":[],"sequence":[]}}')
    return bio.getvalue()


def multi_part_project_bytes(config_bytes, parts, cx, cy):
    parts_xml = []
    component_xml = []
    rel_xml = []
    settings_parts = []
    for index, part in enumerate(parts):
        object_id = 1 + index
        path = f'/3D/Objects/model_{object_id}.model'
        vx = ''.join(f'<vertex x="{base.fmt(x)}" y="{base.fmt(y)}" z="{base.fmt(z)}"/>'
                     for x, y, z in part['verts'])
        tx = ''.join(f'<triangle v1="{a}" v2="{b}" v3="{c}"/>' for a, b, c in part['tris'])
        parts_xml.append((f'3D/Objects/model_{object_id}.model', (
            SUB_OPEN + ' <metadata name="BambuStudio:3mfVersion">1</metadata>\n <resources>\n'
            f'  <object id="{object_id}" p:UUID="000{object_id}0000-81cb-4c03-9d28-80fed5dfa1dc" type="model">\n   <mesh>\n'
            f'    <vertices>{vx}</vertices>\n    <triangles>{tx}</triangles>\n'
            '   </mesh>\n  </object>\n </resources>\n</model>\n')))
        uuid = f'000{object_id}0000-b206-40ff-9872-83e8017abed1'
        component_xml.append(
            f'    <component p:path="{path}" objectid="{object_id}" p:UUID="{uuid}" '
            'transform="1 0 0 0 1 0 0 0 1 0 0 0"/>\n')
        rel_xml.append(
            f' <Relationship Target="{path}" Id="rel-{object_id}" '
            'Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>\n')
        meta = ''.join(f'<metadata key="{k}" value="{v}"/>' for k, v in part['meta'].items())
        settings_parts.append(
            f'    <part id="{object_id}" subtype="{part["subtype"]}">'
            f'<metadata key="name" value="{quick_name(part["name"])}"/>'
            '<metadata key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"/>'
            f'{meta}</part>\n')
    main = (XML_DECL + MODEL_OPEN +
            ' <metadata name="Application">BambuStudio-02.08.01.55</metadata>\n'
            ' <metadata name="OrcaSlicer">2.5.5</metadata>\n'
            ' <metadata name="BambuStudio:3mfVersion">1</metadata>\n'
            ' <metadata name="CreationDate"></metadata>\n <metadata name="ModificationDate"></metadata>\n'
            ' <resources>\n  <object id="2" p:UUID="00000001-61cb-4c03-9d28-80fed5dfa1dc" type="model">\n'
            '   <components>\n' + ''.join(component_xml) +
            '   </components>\n  </object>\n </resources>\n'
            ' <build p:UUID="2c7c17d8-22b5-4d84-8835-1976022ea369">\n'
            f'  <item objectid="2" p:UUID="00000002-b1ec-4553-aec9-835e5b724bb4" '
            f'transform="1 0 0 0 1 0 0 0 1 {base.fmt(cx)} {base.fmt(cy)} 0" printable="1"/>\n'
            ' </build>\n</model>\n')
    ms = ('<?xml version="1.0" encoding="UTF-8"?>\n<config>\n'
          '  <object id="2" auto_drop="1">\n'
          '    <metadata key="name" value="two_part_modifier"/>\n' +
          ''.join(settings_parts) +
          '  </object>\n  <plate>\n'
          '    <metadata key="plater_id" value="1"/>\n'
          '    <metadata key="plater_name" value=""/>\n'
          '    <metadata key="locked" value="false"/>\n'
          '    <metadata key="filament_map_mode" value="Auto For Flush"/>\n'
          '    <model_instance>\n'
          '      <metadata key="object_id" value="2"/>\n'
          '      <metadata key="instance_id" value="0"/>\n'
          '      <metadata key="identify_id" value="1"/>\n'
          '    </model_instance>\n  </plate>\n  <assemble>\n  </assemble>\n</config>\n')
    import io
    bio = io.BytesIO()
    with zipfile.ZipFile(bio, 'w', zipfile.ZIP_DEFLATED) as z:
        z.writestr('[Content_Types].xml', CONTENT_TYPES)
        z.writestr('_rels/.rels', ROOT_RELS)
        z.writestr('3D/3dmodel.model', main)
        z.writestr('3D/_rels/3dmodel.model.rels',
                   '<?xml version="1.0" encoding="UTF-8"?>\n'
                   '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">\n' +
                   ''.join(rel_xml) + '</Relationships>')
        for path, data in parts_xml:
            z.writestr(path, data)
        z.writestr('Metadata/project_settings.config', config_bytes)
        z.writestr('Metadata/model_settings.config', ms)
        z.writestr('Metadata/slice_info.config', SLICE_INFO)
        z.writestr('Metadata/filament_sequence.json',
                   '{"plate_1":{"nozzle_sequence":[],"optimal_assignment":[],"sequence":[]}}')
    return bio.getvalue()


def fit_and_build_parts(mesh_data, cfg):
    parts = mesh_data['parts']
    all_verts = [v for part in parts for v in part['verts']]
    fitted_all, _, scale = fit_mesh((all_verts, []), cfg)
    out = []
    offset = 0
    for part in parts:
        count = len(part['verts'])
        out.append({**part, 'verts': fitted_all[offset:offset + count]})
        offset += count
    return out, scale


def quick_name(name):
    return re.sub(r'[^A-Za-z0-9_.-]', '_', name)


def replace_config(project_data, config):
    import io
    zin = zipfile.ZipFile(io.BytesIO(project_data))
    bio = io.BytesIO()
    with zipfile.ZipFile(bio, 'w', zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if item.filename == 'Metadata/project_settings.config':
                data = json.dumps(config, indent=4).encode()
            zout.writestr(item, data)
    return bio.getvalue()


def parse_area(cfg):
    area = cfg.get('printable_area')
    text = ' '.join(str(x) for x in area) if isinstance(area, list) else str(area or '')
    pts = [(float(a), float(b)) for a, b in re.findall(r'(-?\d+(?:\.\d+)?)x(-?\d+(?:\.\d+)?)', text)]
    if not pts:
        return 0.0, 0.0, 200.0, 200.0
    xs = [p[0] for p in pts]
    ys = [p[1] for p in pts]
    return min(xs), min(ys), max(xs), max(ys)


def fit_mesh(mesh, cfg):
    verts, tris = mesh
    cx0, cy0, cx1, cy1 = parse_area(cfg)
    bw, bh = cx1 - cx0, cy1 - cy0
    try:
        ph = float(cfg.get('printable_height', 200))
    except Exception:
        ph = 200.0
    xs = [v[0] for v in verts]
    ys = [v[1] for v in verts]
    zs = [v[2] for v in verts]
    dx = max(xs) - min(xs)
    dy = max(ys) - min(ys)
    dz = max(zs) - min(zs)
    scale = 1.0
    if dx > 0 and dy > 0 and dz > 0:
        scale = min(scale, 0.8 * max(bw, 1.0) / dx, 0.8 * max(bh, 1.0) / dy,
                    0.8 * max(ph, 1.0) / dz)
    scale = max(scale, 1e-6)
    mx = (max(xs) + min(xs)) / 2.0
    my = (max(ys) + min(ys)) / 2.0
    mz = min(zs)
    out = []
    for x, y, z in verts:
        out.append(((x - mx) * scale, (y - my) * scale, (z - mz) * scale))
    return out, tris, scale


# ---- run / compare ----

def run_side(binary, work, cpu, native, project_name='project.3mf', timeout=None):
    cwd = work / ('native' if native else 'ares')
    (cwd / 'out').mkdir(parents=True, exist_ok=True)
    env = base.base_env(cpu)
    if native:
        env['ORCA_JOB_APPDIR'] = str(HOME / 'ares-coord/jobs255' / f'w43-841-{cpu}')
        env['ORCA_REPLAY_BIN'] = str(REPLAY)
        env['ORCA_REPLAY_SEED'] = '0'
        env['ORCA_REPLAY_CPU'] = str(cpu)
    limit = 32000000 if native else 8000000
    cmd = ['taskset', '-c', str(cpu), 'nice', '-n', '10', 'bash', '-c',
           f'ulimit -v {limit}; exec "$@"', 'bash', str(binary),
           '--slice', '0', '--outputdir', 'out', project_name]
    t0 = time.monotonic()
    p = subprocess.run(cmd, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout)
    gcodes = {}
    for fp in sorted((cwd / 'out').rglob('*.gcode')) if (cwd / 'out').exists() else []:
        gcodes[fp.relative_to(cwd).as_posix()] = fp.read_bytes()
    return {'rc': p.returncode, 'timed_out': False, 'seconds': round(time.monotonic() - t0, 2),
            'stdout': p.stdout.decode('utf-8', 'replace'), 'stderr': p.stderr.decode('utf-8', 'replace'),
            'gcodes': gcodes, 'cwd': str(cwd)}


def copy_project(project, work):
    for side in ('native', 'ares'):
        d = work / side
        shutil.rmtree(d, ignore_errors=True)
        d.mkdir(parents=True)
        (d / 'project.3mf').write_bytes(project)


def memory_failure(side):
    text = side.get('stdout', '') + '\n' + side.get('stderr', '')
    return bool(re.search(r'bad_alloc|Cannot allocate memory|out of memory|Out of memory|'
                          r'failed to allocate|allocation failed|MemoryError', text))


def hash_gcode(gcodes):
    return {k: hashlib.sha256(v).hexdigest() for k, v in sorted(gcodes.items())}


def message_lines(side):
    return base.norm_msg(side['stdout'], side['cwd']) + base.norm_msg(side['stderr'], side['cwd'])


def side_signature(side):
    if side['rc'] == 0 and side['gcodes']:
        return ('ok', side['rc'], tuple(base.norm_gcode(side['gcodes'][sorted(side['gcodes'])[0]])))
    return ('refuse', side['rc'], tuple(message_lines(side)))


# ---- case plan ----

def load_printers():
    rows = []
    for i in range(4):
        p = CONFIG_ROOT / f'ares_{i}' / 'ares.jsonl'
        for line in p.read_text().splitlines():
            if line.strip():
                rows.append(json.loads(line))
    rows.sort(key=lambda r: (r['vendor'], r['machine']))
    return rows


def model_choices():
    return MODELS


def make_plans(rows, options):
    rng = random.Random(SEED)
    model_rng = random.Random(MODEL_SEED)
    candidates = [k for k, opt in sorted(options.items()) if allowed(k, opt)]
    cfg_cache = {}
    support_flags = [True] * (COUNT // 2) + [False] * (COUNT - COUNT // 2)
    rng.shuffle(support_flags)
    multi_flags = [True] * (COUNT // 4) + [False] * (COUNT - COUNT // 4)
    rng.shuffle(multi_flags)
    plans = []
    for index in range(COUNT):
        row = rng.choice(rows)
        cfg_path = row['config']
        if cfg_path not in cfg_cache:
            cfg_cache[cfg_path] = json.loads(Path(cfg_path).read_text(encoding='utf-8-sig'))
        cfg = cfg_cache[cfg_path]
        applicable = []
        for key in candidates:
            if key not in cfg:
                continue
            opt = options[key]
            domain = option_domain(opt)
            if domain is None:
                continue
            val = cfg[key]
            tokens = val if isinstance(val, list) else [val]
            if not tokens:
                continue
            if domain == 'enum':
                if not any(str(t) != str(opt['enum'][0]) for t in tokens) or len(opt['enum']) < 2:
                    pass
                cur = str(tokens[0])
                alt = [v for v in opt['enum'] if str(v) != cur]
                if not alt:
                    continue
            elif domain == 'number':
                if parse_number(tokens[0]) is None:
                    continue
            applicable.append(key)
        chosen = rng.sample(applicable, min(8, len(applicable)))
        specs = []
        for key in chosen:
            opt = options[key]
            domain = option_domain(opt)
            if domain == 'bool':
                specs.append({'key': key, 'mode': 'bool'})
            elif domain == 'enum':
                cur = str(cfg[key][0] if isinstance(cfg[key], list) else cfg[key])
                alt = [v for v in opt['enum'] if str(v) != cur]
                specs.append({'key': key, 'mode': 'enum', 'value': rng.choice(alt)})
            else:
                factors = [0.5, 0.75, 1.25, 1.5, 2.0]
                f = rng.choice(factors)
                alt_f = [x for x in factors if x != f]
                specs.append({'key': key, 'mode': 'number', 'factor': f,
                              'alt_factor': rng.choice(alt_f)})
        model = model_rng.choice(MODELS)
        support = None
        if support_flags[index]:
            st = options.get('support_type')
            ss = options.get('support_style')
            stv = rng.choice(st['enum']) if st and st['enum'] else 'normal(auto)'
            ssv = rng.choice(ss['enum']) if ss and ss['enum'] else 'default'
            support = {'type': stv, 'style': ssv}
        multi = None
        if multi_flags[index]:
            choices = CATALOG.choices(row['vendor'])
            types = sorted(choices)
            k = min(2, len(types))
            chosen_types = rng.sample(types, k)
            filaments = []
            for t in chosen_types:
                filaments.append(rng.choice(choices[t]))
            n = len(filaments)
            if n == 2:
                wall, infill = rng.sample(range(2), 2)
                support_slot = rng.choice(range(2))
            else:
                wall = infill = support_slot = 0
            multi = {'n': n, 'filaments': filaments, 'prime_tower': '1',
                     'wall': wall, 'infill': infill, 'support': support_slot}
        plans.append({'index': index, 'vendor': row['vendor'], 'machine': row['machine'],
                      'config': cfg_path, 'model': model, 'options': specs,
                      'support': support, 'multi': multi,
                      'support_flag': support_flags[index], 'multi_flag': multi_flags[index]})
    return plans


def compose_filaments(plan, row, config, project, cpu, work):
    multi = plan['multi']
    if multi is None:
        return config, project
    import io, copy
    files = [f['path'] for f in multi['filaments']]
    n = len(files)
    inter = copy.deepcopy(config)
    default_name = row['filaments'][0] if row.get('filaments') else str(config.get('filament_settings_id', [''])[0])
    ids = config.get('filament_ids', [])
    first_id = ids[0] if isinstance(ids, list) and ids else ''
    inter['filament_settings_id'] = [default_name] * n
    inter['filament_ids'] = [first_id] * n
    # use the same normalized mesh as this case; caller passes project with current mesh? rebuild below
    return inter, project


def apply_plan(config, plan, options):
    applied = {}
    for spec in plan['options']:
        key = spec['key']
        if key not in options:
            continue
        if mutate(config, key, options[key], dict(spec)):
            applied[key] = config[key]
    if plan['support']:
        config['enable_support'] = '1'
        config['support_type'] = plan['support']['type']
        config['support_style'] = plan['support']['style']
        applied['enable_support'] = '1'
        applied['support_type'] = plan['support']['type']
        applied['support_style'] = plan['support']['style']
    if plan['multi']:
        m = plan['multi']
        config['enable_prime_tower'] = m['prime_tower']
        applied['enable_prime_tower'] = m['prime_tower']
        wall, infill, support_slot = m['wall'], m['infill'], m['support']
        for key in ('outer_wall_filament_id', 'inner_wall_filament_id'):
            config[key] = str(wall); applied[key] = str(wall)
        for key in ('sparse_infill_filament_id', 'internal_solid_filament_id',
                    'top_surface_filament_id', 'bottom_surface_filament_id'):
            config[key] = str(infill); applied[key] = str(infill)
        for key in ('support_filament', 'support_interface_filament'):
            config[key] = str(support_slot); applied[key] = str(support_slot)
        applied['filament_settings_id'] = config.get('filament_settings_id')
        applied['filament_ids'] = config.get('filament_ids')
    return applied


def build_case_project(plan, row, mesh_data, options, cpu):
    work = TMP / f'work-{plan["index"]:04d}-{threading.get_ident()}'
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    project = None
    try:
        base_cfg = json.loads(Path(plan['config']).read_text(encoding='utf-8-sig'))
        # fit mesh to this printer's bed/config
        cfg_for_bed = base_cfg
        special = isinstance(mesh_data, dict)
        if special:
            parts_mesh, scale = fit_and_build_parts(mesh_data, cfg_for_bed)
            verts = tris = None
        else:
            verts, tris, scale = fit_mesh(mesh_data, cfg_for_bed)
            parts_mesh = None
        def make_project(config_bytes):
            if special:
                return multi_part_project_bytes(config_bytes, parts_mesh, cx, cy)
            return project_bytes(config_bytes, verts, tris, cx, cy, plan['model'])
        cx0, cy0, cx1, cy1 = parse_area(cfg_for_bed)
        cx, cy = (cx0 + cx1) / 2.0, (cy0 + cy1) / 2.0
        if plan['multi'] is None:
            config = base_cfg
            applied = apply_plan(config, plan, options)
            cfg_bytes = json.dumps(config, indent=4).encode()
            project = make_project(cfg_bytes)
            return project, applied, scale, config
        # multi: expand filament slots so CLI accepts N loaded filaments, then compose.
        multi = plan['multi']
        n = multi['n']
        inter = dict(base_cfg)
        default_name = row['filaments'][0] if row.get('filaments') else str(base_cfg.get('filament_settings_id', [''])[0])
        ids = base_cfg.get('filament_ids', [])
        first_id = ids[0] if isinstance(ids, list) and ids else ''
        inter['filament_settings_id'] = [default_name] * n
        inter['filament_ids'] = [first_id] * n
        inter_bytes = make_project(json.dumps(inter, indent=4).encode())
        (work / 'inter.3mf').write_bytes(inter_bytes)
        env = base.base_env(cpu)
        preset_paths = []
        for slot, filament in enumerate(multi['filaments']):
            raw_preset = json.loads(Path(filament['path']).read_text(encoding='utf-8-sig'))
            if raw_preset.get('from') not in ('system', 'User', 'user'):
                raw_preset['from'] = 'system'
                patched = work / f'filament_{slot}.json'
                patched.write_text(json.dumps(raw_preset), encoding='utf-8')
                preset_paths.append(str(patched))
            else:
                preset_paths.append(filament['path'])
        files = ';'.join(preset_paths)
        p = subprocess.run(['nice', '-n', '10', str(ARES), '--load-filaments', files,
                            '--export-3mf', 'composed.3mf', 'inter.3mf'],
                           cwd=work, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if p.returncode != 0 or not (work / 'composed.3mf').exists():
            if b'Param values in 3mf/config error' in p.stderr:
                config = inter
                applied = apply_plan(config, plan, options)
                return make_project(json.dumps(config, indent=4).encode()), applied, scale, config
            raise RuntimeError(f'compose filaments rc={p.returncode}: {p.stderr[-300:]}')
        comp = (work / 'composed.3mf').read_bytes()
        import io
        z = zipfile.ZipFile(io.BytesIO(comp))
        config = json.loads(z.read('Metadata/project_settings.config'))
        applied = apply_plan(config, plan, options)
        project = replace_config(comp, config)
        return project, applied, scale, config
    finally:
        shutil.rmtree(work, ignore_errors=True)


def process_case(plan, row, mesh_data, options, outdir, keep_left, lock_state, save_cases=frozenset()):
    work = TMP / f'case-{plan["index"]:04d}-{threading.get_ident()}'
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    cpu = plan['index'] % 4
    result = {'index': plan['index'], 'vendor': plan['vendor'], 'machine': plan['machine'],
              'model': plan['model'], 'support': plan['support'], 'multi': plan['multi'],
              'options': plan['options'], 'config': plan['config']}
    try:
        project, applied, scale, final_cfg = build_case_project(plan, row, mesh_data, options, cpu)
        save = plan['index'] in save_cases
        if save:
            CASES.mkdir(parents=True, exist_ok=True)
            (CASES / f'{plan["index"]}.3mf').write_bytes(project)
        result['changed'] = list(applied)
        result['changed_values'] = {k: applied[k] for k in applied}
        result['scale'] = round(scale, 6)
        copy_project(project, work)
        native = run_side(SEEDED, work, cpu, True)
        ares = run_side(ARES, work, cpu, False)
        if save:
            for side, side_result in (('native', native), ('ares', ares)):
                gcodes = side_result['gcodes']
                if gcodes:
                    name = sorted(gcodes)[0]
                    (CASES / f'{plan["index"]}-{side}.gcode').write_bytes(gcodes[name])
        result['native_seconds'] = native['seconds']
        result['ares_seconds'] = ares['seconds']
        if memory_failure(native) and ares['rc'] == 0 and ares['gcodes']:
            result['status'] = 'original_out_of_memory'
            result['native_rc'] = native['rc']
            result['ares_rc'] = ares['rc']
            result['native_message'] = '\n'.join(message_lines(native))[:1000]
            return result
        if memory_failure(ares):
            result['status'] = 'different'
            result['kind'] = 'ares_out_of_memory'
            result['detail'] = ['ares out of memory']
            result['native_rc'] = native['rc']; result['ares_rc'] = ares['rc']
            return result
        cmp = base.compare_sides(native, ares)
        result.update({k: v for k, v in cmp.items() if k not in ('native_seconds', 'ares_seconds')})
        result['native_gcode_sha256'] = hash_gcode(native['gcodes'])
        result['ares_gcode_sha256'] = hash_gcode(ares['gcodes'])
        if result['status'] != 'equal':
            # second run of original on the same input
            copy_project(project, work)
            native2 = run_side(SEEDED, work, cpu, True)
            if result['status'] == 'original_crashes' and native2['rc'] < 0:
                result['original_second_stable'] = True
            elif side_signature(native) != side_signature(native2):
                result['status'] = 'original_second_run_diff'
                result['detail'] = [f'original run 1 vs run 2: rc={native["rc"]} vs {native2["rc"]}']
            else:
                result['original_second_stable'] = True
        if keep_left and result['status'] == 'equal':
            with lock_state['lock']:
                if lock_state['kept'] < keep_left:
                    k = lock_state['kept']
                    lock_state['kept'] += 1
                    for side, x in (('native', native), ('ares', ares)):
                        for name, data in x['gcodes'].items():
                            dst = outdir / 'smoke_gcode' / f'{plan["index"]:03d}-{side}-{Path(name).name}'
                            dst.parent.mkdir(parents=True, exist_ok=True)
                            dst.write_bytes(data)
        return result
    finally:
        shutil.rmtree(work, ignore_errors=True)


def main():
    base.check_ares_resources()
    ap = argparse.ArgumentParser()
    ap.add_argument('--out', default=str(EVIDENCE))
    ap.add_argument('--limit', type=int, default=None)
    ap.add_argument('--filter', default=None)
    ap.add_argument('--fresh', action='store_true')
    ap.add_argument('--keep-gcode', type=int, default=0)
    ap.add_argument('--save-cases', default='')
    args = ap.parse_args()
    save_cases = {int(x) for x in args.save_cases.split(',') if x.strip()}
    outdir = Path(args.out)
    outdir.mkdir(parents=True, exist_ok=True)
    TMP.mkdir(parents=True, exist_ok=True)
    rows = load_printers()
    options = parse_options()
    print('options', len(options), 'eligible', sum(1 for k, o in options.items() if allowed(k, o)), flush=True)
    models = decode_models()
    print('models', {k: (len(v['parts']) if isinstance(v, dict) else len(v[1])) for k, v in models.items()}, flush=True)
    plans = make_plans(rows, options)
    print('plans', len(plans), 'support', sum(p['support'] is not None for p in plans),
          'multi', sum(p['multi'] is not None for p in plans), flush=True)
    results_path = outdir / 'results.jsonl'
    if args.fresh:
        results_path.unlink(missing_ok=True)
        shutil.rmtree(outdir / 'smoke_gcode', ignore_errors=True)
    done = set()
    if results_path.exists():
        for line in results_path.read_text().splitlines():
            if line.strip():
                try:
                    done.add(json.loads(line)['index'])
                except Exception:
                    pass
    todo = [p for p in plans if p['index'] not in done]
    if save_cases:
        todo = [p for p in todo if p['index'] in save_cases]
    if args.filter:
        todo = [p for p in todo if args.filter in f"{p['vendor']}/{p['machine']}"]
    if args.limit is not None:
        todo = todo[:args.limit]
    print('todo', len(todo), flush=True)
    row_by_key = {(r['vendor'], r['machine']): r for r in rows}
    lock = threading.Lock()
    lock_state = {'lock': lock, 'kept': 0}
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as ex:
        futs = {ex.submit(process_case, plan, row_by_key[(plan['vendor'], plan['machine'])],
                          models[plan['model']], options, outdir, args.keep_gcode, lock_state,
                          save_cases): plan
                for plan in todo}
        for n, fut in enumerate(concurrent.futures.as_completed(futs), 1):
            plan = futs[fut]
            try:
                res = fut.result()
                with lock:
                    with open(results_path, 'a') as f:
                        f.write(json.dumps(res) + '\n')
                        f.flush()
                detail = res.get('detail') or ['']
                first = detail[0] if isinstance(detail, list) and detail else str(detail)
                print(f"{n}/{len(todo)} {res['status']} {plan['vendor']}/{plan['machine']} {str(first)[:180]}", flush=True)
            except Exception as e:
                import traceback
                traceback.print_exc()
                with lock:
                    with open(results_path, 'a') as f:
                        f.write(json.dumps({'index': plan['index'], 'vendor': plan['vendor'],
                                            'machine': plan['machine'], 'status': 'harness_error',
                                            'error': str(e)}) + '\n')
                        f.flush()
                print('ERROR', plan['index'], plan['vendor'], plan['machine'], e, flush=True)


if __name__ == '__main__':
    main()
