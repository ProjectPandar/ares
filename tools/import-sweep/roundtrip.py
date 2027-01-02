#!/usr/bin/env python3
"""TODO 821 step 2: round-trip every sampled parity 3MF through both exporters."""
import argparse
import concurrent.futures
import hashlib
import json
import os
import random
import re
import shutil
import subprocess
import sys
import time
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import run_sweep as rs

ROOT = Path(__file__).resolve().parents[2]
EVIDENCE = Path.home() / 'ares-evidence/w43/todo821'
SEED = 20270102
SAMPLE_LIMIT = 250
DATE_VALUE_RE = re.compile(r'\d{4}-\d{2}-\d{2}|\d{2}:\d{2}:\d{2}')
UUID_RE = re.compile(r'(?:\bp:)?UUID="[^"]*"')
IDENTIFY_RE = re.compile(r'(<metadata key="identify_id" value=")[^"]*(")')
DATE_META_RE = re.compile(
    r'(<metadata name="(?:CreationDate|ModificationDate)">)[^<]*(</metadata>)'
)


def group_of(rel):
    parts = Path(rel).parts
    if len(parts) <= 3:
        return 'parity-top'
    return parts[2]


def prepare(outdir, fresh=False):
    corpus = outdir / 'corpus2'
    manifest_path = outdir / 'manifest2.json'
    if manifest_path.exists() and not fresh and corpus.exists():
        return json.loads(manifest_path.read_text())['files']
    if corpus.exists():
        shutil.rmtree(corpus)
    corpus.mkdir(parents=True)
    roots = sorted(
        str(p.relative_to(ROOT))
        for p in (ROOT / 'tests/parity').rglob('*')
        if p.is_file() and p.suffix.lower() == '.3mf'
    )
    chosen = sorted(random.Random(SEED).sample(roots, min(SAMPLE_LIMIT, len(roots))))
    rows = []
    for rel in chosen:
        cid = 'source/' + rel
        dest = corpus / cid
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / rel, dest)
        rows.append({
            'id': cid, 'path': cid, 'group': group_of(rel), 'origin': rel,
            'sha256': hashlib.sha256(dest.read_bytes()).hexdigest(),
        })
    generated = sorted((EVIDENCE / 'corpus/generated').glob('*.3mf'))
    for src in generated:
        cid = 'generated/' + src.name
        dest = corpus / cid
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, dest)
        rows.append({
            'id': cid, 'path': cid, 'group': 'generated', 'origin': 'tools/import-sweep/gen_corpus.py',
            'sha256': hashlib.sha256(dest.read_bytes()).hexdigest(),
        })
    fixture = ROOT / 'tests/parity/export-3mf-face-property/face-property.3mf'
    cid = 'generated/face-property.3mf'
    dest = corpus / cid
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(fixture, dest)
    rows.append({
        'id': cid, 'path': cid, 'group': 'generated', 'origin': 'tools/import-sweep/gen_corpus.py --face-fixture',
        'sha256': hashlib.sha256(dest.read_bytes()).hexdigest(),
    })
    manifest_path.write_text(json.dumps({'seed': SEED, 'sample_limit': SAMPLE_LIMIT, 'files': rows}, indent=2))
    return rows


def run_command(case, label, binary, args, cpu, work, native, timeout):
    cwd = work / case['slug'] / label
    if cwd.exists():
        shutil.rmtree(cwd)
    cwd.mkdir(parents=True)
    for name, src in case['_inputs'].items():
        if src is not None:
            shutil.copyfile(src, cwd / name)
    env = dict(os.environ)
    for k in ('DISPLAY', 'WAYLAND_DISPLAY', 'LD_LIBRARY_PATH'):
        env.pop(k, None)
    env['LC_ALL'] = 'C'
    env['ORCA_JOB_APPDIR'] = str(work / 'jobs255' / f'rt-{cpu}')
    if native:
        env['ORCA_REPLAY_BIN'] = str(rs.REPLAY)
        env['ORCA_REPLAY_SEED'] = '0'
        env['ORCA_REPLAY_CPU'] = str(cpu)
    cmd = ['taskset', '-c', str(cpu), 'nice', '-n', '10', str(binary)] + args
    t0 = time.time()
    try:
        p = subprocess.run(cmd, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout)
        rc, out, err, timed = p.returncode, p.stdout, p.stderr, False
    except subprocess.TimeoutExpired as e:
        rc, out, err, timed = None, e.stdout or b'', e.stderr or b'', True
    return {
        'rc': rc, 'timed_out': timed, 'seconds': round(time.time() - t0, 2),
        'stdout': out.decode('utf-8', 'replace'), 'stderr': err.decode('utf-8', 'replace'),
        'cwd': cwd, 'files': rs.files_in(cwd, ''),
    }


def copy_inputs(src, outdir):
    return {'input.3mf': src}


def slice_command(input_name):
    return ['--load-settings', rs.SETTINGS, '--load-filaments', rs.FILAMENT,
            '--arrange', '1', '--orient', '0', '--slice', '0',
            '--outputdir', 'out', input_name]


def export_command(input_name, output_name, presets=True):
    args = ['--load-settings', rs.SETTINGS, '--load-filaments', rs.FILAMENT] if presets else []
    return args + ['--arrange', '0', '--orient', '0', '--export-3mf', output_name, input_name]


def first_line_diff(a, b):
    al = a.splitlines()
    bl = b.splitlines()
    i = next((k for k, (x, y) in enumerate(zip(al, bl)) if x != y), min(len(al), len(bl)))
    x = al[i][:160] if i < len(al) else b'<eof>'
    y = bl[i][:160] if i < len(bl) else b'<eof>'
    return f'line {i + 1}: {x!r} vs {y!r}'


def compare_slices(base, round_, side):
    diffs = []
    if base['timed_out'] or round_['timed_out']:
        return [f'timeout input={base["timed_out"]} {side}={round_["timed_out"]}']
    if base['rc'] != round_['rc']:
        diffs.append(f'exit input={base["rc"]} {side}={round_["rc"]}')
    ng = {rel: p for rel, p in base['files'].items() if rel.endswith('.gcode')}
    rg = {rel: p for rel, p in round_['files'].items() if rel.endswith('.gcode')}
    if sorted(ng) != sorted(rg):
        diffs.append(f'gcode files input={sorted(ng)} {side}={sorted(rg)}')
        return diffs
    for rel in sorted(ng):
        nb = rs.normalize_member(rel, ng[rel].read_bytes())
        rb = rs.normalize_member(rel, rg[rel].read_bytes())
        if nb != rb:
            diffs.append(f'{rel} {first_line_diff(nb, rb)}')
    if not ng:
        nb = rs.norm_text(base['stderr'], Path(base['cwd']))
        rb = rs.norm_text(round_['stderr'], Path(round_['cwd']))
        if nb != rb:
            diffs.append(f'refusal stderr line {first_line_diff(nb.encode(), rb.encode())}')
    return diffs


def normalized_idempotent_member(name, data):
    if name.endswith('.md5'):
        return b''
    try:
        text = data.decode('utf-8')
    except UnicodeDecodeError:
        return data
    text = DATE_META_RE.sub(r'\1\2', text)
    text = DATE_VALUE_RE.sub('<DATE>', text)
    text = UUID_RE.sub('<UUID>', text)
    text = IDENTIFY_RE.sub(r'\1<ID>\2', text)
    return text.encode()


def archive_ordered(path):
    with zipfile.ZipFile(path) as z:
        return [(info.filename, z.read(info.filename)) for info in z.infolist() if not info.is_dir()]


def compare_3mf_idempotent(first, second):
    diffs = []
    try:
        aa = archive_ordered(first)
        bb = archive_ordered(second)
    except Exception as e:
        return [f'archive: {e}']
    an = [n for n, _ in aa]
    bn = [n for n, _ in bb]
    if an != bn:
        diffs.append(f'members/order {an} vs {bn}')
    am = dict(aa)
    bm = dict(bb)
    for name in sorted(set(am) & set(bm)):
        na = normalized_idempotent_member(name, am[name])
        nb = normalized_idempotent_member(name, bm[name])
        if na == nb:
            continue
        if name.endswith('.json') or name.endswith('project_settings.config'):
            try:
                va = json.loads(am[name].decode('utf-8-sig'))
                vb = json.loads(bm[name].decode('utf-8-sig'))
                parts = []
                for key in sorted(set(va) | set(vb)):
                    x, y = va.get(key), vb.get(key)
                    if x == y:
                        continue
                    sx, sy = repr(x), repr(y)
                    if len(sx) > 90:
                        sx = sx[:87] + '...'
                    if len(sy) > 90:
                        sy = sy[:87] + '...'
                    parts.append(f'/{key}: {sx} vs {sy}')
                d = '; '.join(parts[:8]) + (f' (+{len(parts) - 8} more)' if len(parts) > 8 else '')
            except Exception:
                d = None
            diffs.append(f'{name}: {d or first_line_diff(na, nb)}')
        else:
            diffs.append(f'{name}: {first_line_diff(na, nb)}')
    return diffs


def preserve_failure(outdir, case, dirs, extra):
    dst = outdir / 'diffs' / case['slug']
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    meta = {'id': case['id'], 'group': case['group'], 'origin': case['origin'], 'extra': extra, 'dirs': {}}
    for label, res in dirs.items():
        saved = {}
        for rel, path in res['files'].items():
            if rel == 'input.3mf' or rel.endswith('.log') or rel == 'argv.json':
                continue
            if rel.endswith(('.gcode', '.3mf', '.stl', '.config', '.model')):
                target = dst / label / rel
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(path, target)
                saved[rel] = str(target.relative_to(outdir))
        meta['dirs'][label] = {'rc': res['rc'], 'files': saved, 'stderr': res['stderr'][-1000:]}
    (dst / 'meta.json').write_text(json.dumps(meta, indent=2))


def process_case(case, work, outdir):
    cid = case['id']
    slug = f'c{case["index"]:03d}'
    case = dict(case, slug=slug)
    cpu = case['cpu']
    src = Path(case['_corpus']) / case['path']
    base_dir = work / slug
    if base_dir.exists():
        shutil.rmtree(base_dir)
    base_dir.mkdir(parents=True)
    dirs = {}
    try:
        # Ares export a.3mf
        case['_inputs'] = copy_inputs(src, base_dir)
        a_export = run_command(case, 'a_export', rs.ARES, export_command('input.3mf', 'a.3mf'), cpu, work, False, 60)
        dirs['a_export'] = a_export
        a_path = a_export['cwd'] / 'a.3mf'
        a_available = a_export['rc'] == 0 and a_path.exists()
        # original export o.3mf
        case['_inputs'] = copy_inputs(src, base_dir)
        o_export = run_command(case, 'b_export', rs.SEEDED, export_command('input.3mf', 'o.3mf'), cpu, work, True, 60)
        dirs['b_export'] = o_export
        o_path = o_export['cwd'] / 'o.3mf'
        o_available = o_export['rc'] == 0 and o_path.exists()
        # base slices of input
        case['_inputs'] = copy_inputs(src, base_dir)
        n_base = run_command(case, 'a_native_input', rs.SEEDED, slice_command('input.3mf'), cpu, work, True, 120)
        dirs['a_native_input'] = n_base
        case['_inputs'] = copy_inputs(src, base_dir)
        a_base = run_command(case, 'b_ares_input', rs.ARES, slice_command('input.3mf'), cpu, work, False, 120)
        dirs['b_ares_input'] = a_base
        # a: native slices a.3mf
        a_diffs = []
        if a_available:
            case['_inputs'] = {'a.3mf': a_path}
            n_a = run_command(case, 'a_native_a', rs.SEEDED, slice_command('a.3mf'), cpu, work, True, 120)
            dirs['a_native_a'] = n_a
            a_diffs = compare_slices(n_base, n_a, 'a.3mf')
        else:
            a_diffs = [f'Ares export rc={a_export["rc"]} out={a_available}']
        # b: Ares slices o.3mf
        b_diffs = []
        if o_available:
            case['_inputs'] = {'o.3mf': o_path}
            a_o = run_command(case, 'b_ares_o', rs.ARES, slice_command('o.3mf'), cpu, work, False, 120)
            dirs['b_ares_o'] = a_o
            b_diffs = compare_slices(a_base, a_o, 'o.3mf')
        else:
            b_diffs = [f'original export rc={o_export["rc"]} out={o_available}']
        # c: Ares saves a.3mf again
        c_diffs = []
        if a_available:
            case['_inputs'] = {'a.3mf': a_path}
            c_export = run_command(case, 'c_export', rs.ARES, export_command('a.3mf', 'a2.3mf', presets=True), cpu, work, False, 60)
            dirs['c_export'] = c_export
            a2_path = c_export['cwd'] / 'a2.3mf'
            if c_export['rc'] == 0 and a2_path.exists():
                c_diffs = compare_3mf_idempotent(a_path, a2_path)
            else:
                c_diffs = [f'second Ares export rc={c_export["rc"]} out={a2_path.exists()}']
        else:
            c_diffs = ['no a.3mf']
        combined = [f'a: {d}' for d in a_diffs] + [f'b: {d}' for d in b_diffs] + [f'c: {d}' for d in c_diffs]
        row = {
            'index': case['index'], 'id': cid, 'path': case['path'], 'group': case['group'],
            'origin': case['origin'], 'sha256': case['sha256'],
            'a': {'equal': not a_diffs, 'diffs': a_diffs},
            'b': {'equal': not b_diffs, 'diffs': b_diffs},
            'c': {'equal': not c_diffs, 'diffs': c_diffs},
            'status': 'equal' if not combined else 'different',
            'diffs': combined,
            'seconds': {k: v['seconds'] for k, v in dirs.items()},
        }
        if combined:
            preserve_failure(outdir, case, dirs, {'diffs': combined})
        with open(outdir / 'results.jsonl', 'a') as f:
            f.write(json.dumps(row) + '\n')
            f.flush()
        return row
    finally:
        shutil.rmtree(base_dir, ignore_errors=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--out', default=str(EVIDENCE / 'roundtrip'))
    ap.add_argument('--workers', type=int, default=4)
    ap.add_argument('--limit', type=int, default=None)
    ap.add_argument('--filter', default=None)
    ap.add_argument('--fresh', action='store_true')
    args = ap.parse_args()
    outdir = Path(args.out)
    outdir.mkdir(parents=True, exist_ok=True)
    work = outdir / 'work'
    work.mkdir(parents=True, exist_ok=True)
    rows = prepare(outdir, fresh=False)
    if args.fresh:
        (outdir / 'results.jsonl').unlink(missing_ok=True)
        shutil.rmtree(outdir / 'diffs', ignore_errors=True)
    done = set()
    rp = outdir / 'results.jsonl'
    if rp.exists():
        for line in rp.read_text().splitlines():
            try:
                done.add(json.loads(line)['id'])
            except Exception:
                pass
    todo = []
    for i, row in enumerate(rows):
        if args.filter and args.filter not in row['id']:
            continue
        if row['id'] in done:
            continue
        r = dict(row)
        r['index'] = i
        r['_corpus'] = str(outdir / 'corpus2')
        todo.append(r)
    if args.limit:
        todo = todo[:args.limit]
    print('to run', len(todo), flush=True)
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as ex:
        futs = {}
        for i, row in enumerate(todo):
            row['cpu'] = i % args.workers
            futs[ex.submit(process_case, row, work, outdir)] = row
        for n, fut in enumerate(concurrent.futures.as_completed(futs), 1):
            row = futs[fut]
            try:
                res = fut.result()
                print(f'{n}/{len(todo)} {res["status"]} {res["id"]} {res["diffs"][:1]}', flush=True)
            except Exception as e:
                import traceback
                traceback.print_exc()
                print(f'{n}/{len(todo)} ERROR {row["id"]}: {e}', flush=True)


if __name__ == '__main__':
    main()
