from hashlib import sha256
from io import BytesIO
from pathlib import Path, PurePosixPath
import argparse
import json
import re
import sys
import tempfile
import zipfile


PROJECT = 'Metadata/project_settings.config'
LAYOUTS = (['\t', ': ', '\n'], ['\t', ': ', ''], [4, ': ', ''], [None, ':', ''])
ROOT = Path(__file__).resolve().parents[2]
SOURCES = ROOT / 'tests/fixtures'
OUTPUT = ROOT / '.generated-fixtures'


def digest(data):
    return sha256(data).hexdigest()


def check_hash(data, expected, label):
    if digest(data) != expected:
        raise ValueError(f'hash mismatch: {label}')


def unique_keys(pairs):
    found = {}
    for key, value in pairs:
        if key in found:
            raise ValueError(f'duplicate key: {key}')
        found[key] = value
    return found


def read_recipe(path, expected=None):
    raw = path.read_bytes()
    if expected is not None:
        check_hash(raw, expected, path)
    value = json.loads(raw, object_pairs_hook=unique_keys)
    canonical = json.dumps(value, sort_keys=True, indent=2, ensure_ascii=False) + '\n'
    if canonical.encode() != raw:
        raise ValueError(f'non-canonical JSON: {path}')
    return value


class Utf8ZipInfo(zipfile.ZipInfo):
    def _encodeFilenameFlags(self):
        return self.filename.encode('utf-8'), self.flag_bits | 0x800


def write_archive(members):
    stream = BytesIO()
    with zipfile.ZipFile(stream, 'w') as archive:
        for name, payload in sorted(members.items()):
            info = Utf8ZipInfo(name)
            info.create_system = 3
            info.external_attr = 0o100644 << 16
            archive.writestr(info, payload)
    return stream.getvalue()


def read_members(sources, members):
    payloads = {}
    for name, (folder, filename) in members.items():
        member = PurePosixPath(name)
        if (str(member) != name or member.is_absolute() or not member.parts
                or '..' in member.parts or '\\' in name or name == PROJECT):
            raise ValueError(f'unsupported archive member: {name}')
        mesh = bool(re.fullmatch(r'3D/Objects/[^/]+\.model', name))
        expected_folder, extension = ('legacy-meshes', 'model') if mesh else ('fixed-members', 'txt')
        if folder != expected_folder or not re.fullmatch(rf'[a-f0-9]{{64}}\.{extension}', filename):
            raise ValueError(f'invalid source path for {name}')
        payload = (sources / folder / filename).read_bytes()
        check_hash(payload, filename.split('.')[0], filename)
        payloads[name] = payload
    return payloads


def read_case(sources, delta_path, record):
    delta = read_recipe(delta_path, record['delta_sha256'])
    if set(delta) != {'base', 'project_settings'} or not re.fullmatch(r'[0-9a-f]{16}', delta['base']):
        raise ValueError(f'invalid delta: {delta_path}')
    base_path = sources / 'bases' / f'{delta["base"]}.json'
    base = read_recipe(base_path, record['base_sha256'])
    if set(base) != {'layout', 'profile', 'members'} or base['layout'] not in LAYOUTS:
        raise ValueError(f'invalid base: {base_path}')
    if not re.fullmatch(r'[a-z0-9-]+', base['profile']):
        raise ValueError(f'invalid settings profile: {base_path}')
    profile_path = sources / 'profiles' / f'{base["profile"]}.json'
    settings = read_recipe(profile_path, record['profile_sha256'])
    for key, value in delta['project_settings'].items():
        if value is None:
            if key not in settings:
                raise ValueError(f'cannot delete absent project setting: {key}')
            del settings[key]
        else:
            settings[key] = value
    members = read_members(sources, base['members'])
    legacy_meshes = [filename.split('.')[0] for folder, filename in base['members'].values()
                     if folder == 'legacy-meshes']
    if sorted(legacy_meshes) != sorted(record['legacy_meshes']):
        raise ValueError(f'legacy mesh hashes mismatch: {base_path}')
    indent, colon, newline = base['layout']
    serialized = json.dumps(settings, sort_keys=True, ensure_ascii=False,
                            indent=indent, separators=(',', colon)) + newline
    members[PROJECT] = serialized.encode()
    return members


def restore(output, records):
    files = {path.relative_to(output).as_posix() for path in output.rglob('*') if path.is_file()}
    missing = records.keys() - files
    extra = files - records.keys()
    if missing or extra:
        raise ValueError(f'{output}: missing {sorted(missing)}, extra {sorted(extra)}')
    for name, record in records.items():
        check_hash((output / name).read_bytes(), record['archive_sha256'], output / name)


def run(check):
    manifest = read_recipe(SOURCES / 'generated-fixtures.sha256')
    check_hash(Path(__file__).read_bytes(), manifest['tool_sha256'], 'assembler')
    records = manifest['outputs']
    if not records:
        raise ValueError('empty fixture manifest')
    for name in records:
        if not re.fullmatch(r'tests/parity/validation/[a-z0-9.-]+\.3mf', name):
            raise ValueError(f'invalid fixture output path: {name}')
    if check or OUTPUT.exists():
        restore(OUTPUT, records)
        for name, record in records.items():
            read_case(SOURCES, ROOT / Path(name).with_suffix('.fixture.json'), record)
        return
    with tempfile.TemporaryDirectory(prefix='.generated-fixtures-stage-', dir=ROOT) as temp:
        stage = Path(temp) / 'fixtures'
        for name, record in records.items():
            delta = ROOT / Path(name).with_suffix('.fixture.json')
            output = stage / name
            output.parent.mkdir(parents=True, exist_ok=True)
            output.write_bytes(write_archive(read_case(SOURCES, delta, record)))
        restore(stage, records)
        try:
            stage.rename(OUTPUT)
        except OSError:
            if not OUTPUT.is_dir():
                raise
            restore(OUTPUT, records)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description='Restore and verify generated 3MF fixtures.')
    parser.add_argument('--check', action='store_true', help='Require the complete generated output tree.')
    args = parser.parse_args()
    try:
        if sys.version_info[:2] != (3, 12):
            raise ValueError('Python 3.12 is required')
        run(args.check)
    except (OSError, ValueError, TypeError, KeyError, AttributeError) as error:
        parser.exit(1, f'generated fixtures: {error}\n')
