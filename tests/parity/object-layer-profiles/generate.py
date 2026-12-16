"""Authored input variants for the bbs_3mf stored layer profile boundary."""
import hashlib
import json
from pathlib import Path
import re
import zipfile

BASE = Path('.generated-fixtures/tests/parity/validation/object-range-layer-height.3mf')
DEST = Path(__file__).parent
PROFILES = {
    'absent': None,
    'ramp': 'object_id=1|0;0.3;0.3;0.2;0.6;0.1\n',
    'step': 'object_id=1|0;0.3;0.3;0.15;0.6;0.15\n',
}
manifest = {'base': str(BASE), 'base_sha256': hashlib.sha256(BASE.read_bytes()).hexdigest(),
            'removed_member': 'Metadata/layer_config_ranges.xml', 'variants': {}}
with zipfile.ZipFile(BASE) as source:
    for label, profile in PROFILES.items():
        dest = DEST / f'{label}.3mf'
        with zipfile.ZipFile(dest, 'w') as output:
            for name in source.namelist():
                if name != 'Metadata/layer_config_ranges.xml':
                    info = zipfile.ZipInfo(name, date_time=(2026, 10, 13, 0, 0, 0))
                    info.compress_type = zipfile.ZIP_DEFLATED
                    output.writestr(info, source.read(name))
            if profile is not None:
                info = zipfile.ZipInfo('Metadata/layer_heights_profile.txt', date_time=(2026, 10, 13, 0, 0, 0))
                info.compress_type = zipfile.ZIP_DEFLATED
                output.writestr(info, profile)
        manifest['variants'][label] = {'profile': profile, 'sha256': hashlib.sha256(dest.read_bytes()).hexdigest()}
(DEST / 'provenance.json').write_text(json.dumps(manifest, indent=2) + '\n')

# Import controls follow bbs_3mf.cpp:2824-2883; none encode Native outputs.
step = PROFILES['step']
boundaries = {
    'empty': '',
    'four-values': 'object_id=1|0;0.3;0.6;0.3\n',
    'odd-count': 'object_id=1|0;0.3;0.3;0.15;0.6\n',
    'duplicate': step + PROFILES['ramp'],
    'unknown-ordinal': step.replace('object_id=1', 'object_id=9'),
    'malformed-record': 'not-a-record\n',
    'malformed-number': step.replace('|0;', '|not-a-number;'),
    'numeric-prefix': 'object_id= +1tail| 0; +3e-1; .3suffix;1.5e-1tail;0.6 trailing;0.15\n',
    'hex-number': 'object_id=1|0x0;0x1.3333333333333p-2;0.3;0x1.3333333333333p-3;0.6;0.15\n',
    'wrong-top': step.replace('0.6;0.15', '0.7;0.15'),
    'wrong-first': step.replace('|0;0.3;', '|0;0.2;'),
    'repeat-z': 'object_id=1|0;0.3;0.3;0.15;0.45;0.15;0.45;0.1;0.6;0.1\n',
}

def write_variant(label, members, contract):
    dest = DEST / f'{label}.3mf'
    with zipfile.ZipFile(dest, 'w') as output:
        for name, payload in members.items():
            info = zipfile.ZipInfo(name, date_time=(2026, 10, 13, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            output.writestr(info, payload)
    manifest['variants'][label] = dict(contract, sha256=hashlib.sha256(dest.read_bytes()).hexdigest())

with zipfile.ZipFile(DEST / 'absent.3mf') as source:
    absent = {name: source.read(name) for name in source.namelist()}
for label, profile in boundaries.items():
    write_variant(label, dict(absent, **{'Metadata/layer_heights_profile.txt': profile.encode()}), {'profile': profile})
write_variant('member-order', dict(absent, **{
    'metadata/LAYER_HEIGHTS_PROFILE.TXT': PROFILES['ramp'].encode(),
    'Metadata/layer_heights_profile.txt': step.encode(),
}), {'profiles_in_archive_order': [PROFILES['ramp'], step]})

import copy
import uuid
import xml.etree.ElementTree as ET
CORE = 'http://schemas.microsoft.com/3dmanufacturing/core/2015/02'
PRODUCTION = 'http://schemas.microsoft.com/3dmanufacturing/production/2015/06'
ET.register_namespace('', CORE)
ET.register_namespace('p', PRODUCTION)
ET.register_namespace('BambuStudio', 'http://schemas.bambulab.com/package/2021')

def xml_bytes(root):
    return ET.tostring(root, encoding='utf-8', xml_declaration=True)

members = absent.copy()
root = ET.fromstring(members['3D/3dmodel.model'])
resources = root.find(f'{{{CORE}}}resources')
second = copy.deepcopy(resources.find(f'{{{CORE}}}object'))
second.set('id', '3')
for element in second.iter():
    if f'{{{PRODUCTION}}}UUID' in element.attrib:
        element.set(f'{{{PRODUCTION}}}UUID', str(uuid.uuid5(uuid.NAMESPACE_URL, ET.tostring(element).decode())))
second.find(f'{{{CORE}}}components/{{{CORE}}}component').set(f'{{{PRODUCTION}}}path', '/3D/Objects/boundary.stl_2.model')
resources.append(second)
build = root.find(f'{{{CORE}}}build')
first_item = build.find(f'{{{CORE}}}item')
first_item.set('transform', '1 0 0 0 1 0 0 0 1 90 110 0')
second_item = copy.deepcopy(first_item)
second_item.set('objectid', '3')
second_item.set('transform', '1 0 0 0 1 0 0 0 1 130 110 0')
second_item.set(f'{{{PRODUCTION}}}UUID', str(uuid.uuid5(uuid.NAMESPACE_URL, 'layer-profile-object-3')))
build.append(second_item)
members['3D/3dmodel.model'] = xml_bytes(root)
members['3D/Objects/boundary.stl_2.model'] = members['3D/Objects/boundary.stl_1.model']
relations = ET.fromstring(members['3D/_rels/3dmodel.model.rels'])
relation = copy.deepcopy(list(relations)[0]); relation.set('Id', 'rel-2'); relation.set('Target', '/3D/Objects/boundary.stl_2.model'); relations.append(relation)
members['3D/_rels/3dmodel.model.rels'] = xml_bytes(relations).replace(b'ns0:', b'').replace(b'xmlns:ns0=', b'xmlns=')
settings = ET.fromstring(members['Metadata/model_settings.config'])
second_meta = copy.deepcopy(settings.find('object')); second_meta.set('id', '3'); settings.insert(1, second_meta)
plate = settings.find('plate'); second_instance = copy.deepcopy(plate.find('model_instance'))
for element in second_instance:
    if element.get('key') == 'object_id': element.set('value', '3')
    if element.get('key') == 'identify_id': element.set('value', '15')
plate.append(second_instance)
members['Metadata/model_settings.config'] = xml_bytes(settings)
write_variant('two-objects-absent', members, {'transform': 'clone model part to unique source path/id3; placements90,130'})
two_profiles = PROFILES['ramp'] + step.replace('object_id=1', 'object_id=2')
write_variant('two-objects', dict(members, **{'Metadata/layer_heights_profile.txt': two_profiles.encode()}), {'profile': two_profiles, 'baseline': 'two-objects-absent'})

# First source object is on unselected plate2; source ordinal2 remains plate1.
settings = ET.fromstring(members['Metadata/model_settings.config'])
plate = settings.find('plate'); first_instance = plate.find('model_instance'); plate.remove(first_instance)
plate2 = copy.deepcopy(plate)
for element in list(plate2):
    if element.tag == 'model_instance': plate2.remove(element)
    if element.get('key') == 'plater_id': element.set('value', '2')
plate2.append(first_instance); settings.insert(list(settings).index(plate) + 1, plate2)
members['Metadata/model_settings.config'] = xml_bytes(settings)
sequences = json.loads(members['Metadata/filament_sequence.json']); sequences['plate_2'] = sequences['plate_1'].copy()
members['Metadata/filament_sequence.json'] = json.dumps(sequences).encode()
write_variant('selected-plate-absent', members, {'selected_plate': 1, 'source_ordinal': 2})
write_variant('selected-plate', dict(members, **{'Metadata/layer_heights_profile.txt': two_profiles.encode()}), {'profile': two_profiles, 'selected_plate': 1, 'baseline': 'selected-plate-absent'})
with zipfile.ZipFile(BASE) as source:
    ranges = source.read('Metadata/layer_config_ranges.xml')
write_variant('layer-ranges', dict(members, **{'Metadata/layer_config_ranges.xml': ranges}), {'selected_plate': 1, 'kept_member': 'Metadata/layer_config_ranges.xml', 'baseline': 'selected-plate-absent'})

seam = dict(members)
seam_text, painted = re.subn(r'<triangle ', '<triangle paint_seam="4" ', seam['3D/Objects/boundary.stl_2.model'].decode('utf-8'))
assert painted == 60, painted
seam['3D/Objects/boundary.stl_2.model'] = seam_text.encode('utf-8')
write_variant('seam-painted', seam, {'painted_volume': 2, 'baseline': 'selected-plate-absent'})

modifier = {}
for name, payload in members.items():
    if name == '3D/_rels/3dmodel.model.rels':
        text = payload.decode('utf-8')
        add = (' <Relationship Target="/3D/Objects/boundary-modifier.model" Id="rel-3" '
               'Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel" />\n')
        payload = text.replace('</Relationships>', add + '</Relationships>', 1).encode('utf-8')
    elif name == '3D/3dmodel.model':
        text = payload.decode('utf-8')
        needle = ('<component p:path="/3D/Objects/boundary.stl_2.model" objectid="1" '
                  'p:UUID="c2e70468-9e22-5e84-bfe4-9617a455ec6f" '
                  'transform="1 0 0 0 1 0 0 0 1 0 0 0.300000012" />')
        assert needle in text
        extra = (needle + '\n    <component p:path="/3D/Objects/boundary-modifier.model" '
                 'objectid="3" p:UUID="00030000-b206-40ff-9872-83e8017abed1" '
                 'transform="1 0 0 0 1 0 0 0 1 0 0 0.300000012" />')
        payload = text.replace(needle, extra, 1).encode('utf-8')
    elif name == 'Metadata/model_settings.config':
        text = payload.decode('utf-8')
        pos = text.index('<object id="3">')
        end = text.index('</object>', pos)
        add = ('\n    <part id="3" subtype="modifier_part">'
               '<metadata key="name" value="boundary-modifier"/>'
               '<metadata key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0.30000001192092896 0 0 0 1"/>'
               '<metadata key="wall_loops" value="4"/></part>\n  ')
        payload = (text[:end] + add + text[end:]).encode('utf-8')
    modifier[name] = payload
    if name == '3D/Objects/boundary.stl_2.model':
        model = payload.decode('utf-8')
        assert '<object id="1"' in model
        modifier['3D/Objects/boundary-modifier.model'] = model.replace(
            '<object id="1"', '<object id="3"', 1).encode('utf-8')
write_variant('modifier', modifier, {'modifier_object': 3, 'baseline': 'selected-plate-absent'})

transform_group = dict(absent)
root = ET.fromstring(transform_group['3D/3dmodel.model'])
resources = root.find(f'{{{CORE}}}resources')
object_template = resources.find(f'{{{CORE}}}object')
for object_id in (3, 4):
    obj = copy.deepcopy(object_template)
    obj.set('id', str(object_id))
    obj.set(f'{{{PRODUCTION}}}UUID', str(uuid.uuid5(uuid.NAMESPACE_URL, f'transform-group-object-{object_id}')))
    component = obj.find(f'{{{CORE}}}components/{{{CORE}}}component')
    component.set(f'{{{PRODUCTION}}}UUID', str(uuid.uuid5(uuid.NAMESPACE_URL, f'transform-group-component-{object_id}')))
    resources.append(obj)
build = root.find(f'{{{CORE}}}build')
item_template = build.find(f'{{{CORE}}}item')
for child in list(build):
    build.remove(child)
placements = [(2, 0, 90, 110), (3, 90, 130, 110), (4, 0, 170, 110), (4, 90, 60, 180)]
for index, (object_id, angle, x, y) in enumerate(placements):
    item = copy.deepcopy(item_template)
    item.set('objectid', str(object_id))
    item.set(f'{{{PRODUCTION}}}UUID', str(uuid.uuid5(uuid.NAMESPACE_URL, f'transform-group-item-{index}')))
    rotation = '1 0 0 0 1 0 0 0 1' if angle == 0 else '0 1 0 -1 0 0 0 0 1'
    item.set('transform', f'{rotation} {x} {y} 0')
    build.append(item)
transform_group['3D/3dmodel.model'] = xml_bytes(root)
settings = ET.fromstring(transform_group['Metadata/model_settings.config'])
object_template = settings.find('object')
plate = settings.find('plate')
for object_id in (3, 4):
    obj = copy.deepcopy(object_template)
    obj.set('id', str(object_id))
    settings.insert(list(settings).index(plate), obj)
for child in list(plate):
    if child.tag == 'model_instance':
        plate.remove(child)
for index, (object_id, instance_id) in enumerate([(2, 0), (3, 0), (4, 0), (4, 1)]):
    instance = ET.SubElement(plate, 'model_instance')
    for key, value in (('object_id', object_id), ('instance_id', instance_id), ('identify_id', 14 + index)):
        meta = ET.SubElement(instance, 'metadata')
        meta.set('key', key)
        meta.set('value', str(value))
transform_group['Metadata/model_settings.config'] = xml_bytes(settings)
transform_group['Metadata/layer_config_ranges.xml'] = (
    '<?xml version="1.0" encoding="UTF-8"?>\n'
    '<objects>'
    '<object id="1"><range min_z="0.3" max_z="0.6">'
    '<option opt_key="layer_height">0.1</option></range></object>'
    '<object id="2"><range min_z="0.3" max_z="0.6">'
    '<option opt_key="layer_height">0.15</option></range></object>'
    '</objects>\n'
).encode('utf-8')
write_variant('transform-group-ranges', transform_group, {
    'ranges': {'1': 0.1, '2': 0.15},
    'multi_group_source_id': 4,
})

(DEST / 'provenance.json').write_text(json.dumps(manifest, indent=2) + '\n')
