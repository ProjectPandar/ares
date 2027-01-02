"""CLI --info cube10 variants; inputs only, no Native output is read or embedded.

Run from repo root. Derives flipped-winding, degenerate-facet, and open-mesh
binary STLs from tests/parity/cube10.stl and writes them next to this script,
together with a 3MF whose known elements stand inside unknown ones.
"""
import struct
import zipfile
from pathlib import Path

ROOT = Path(__file__).parent
SOURCE = ROOT.parent / 'cube10.stl'


def load_records():
    src = SOURCE.read_bytes()
    count = struct.unpack_from('<I', src, 80)[0]
    records = []
    for i in range(count):
        values = struct.unpack_from('<12fH', src, 84 + i * 50)
        records.append(list(values[:12]) + [values[12]])
    return records


def write_stl(name, records):
    out = bytearray(b'ar' + bytes(78))
    out += struct.pack('<I', len(records))
    for record in records:
        out += struct.pack('<12fH', *record)
    (ROOT / name).write_bytes(bytes(out))


def flip_winding(record):
    record[3:12] = [
        record[9], record[10], record[11],
        record[6], record[7], record[8],
        record[3], record[4], record[5],
    ]


def group(xml):
    return f'<group>{xml}</group>'


def tetrahedron(object_id, x, y, z):
    points = [(0, 0, 0), (x, 0, 0), (0, y, 0), (0, 0, z)]
    faces = [(0, 2, 1), (0, 1, 3), (1, 2, 3), (0, 3, 2)]
    vertices = ''.join('<vertex x="%d" y="%d" z="%d"/>' % point for point in points)
    triangles = ''.join('<triangle v1="%d" v2="%d" v3="%d"/>' % face for face in faces)
    mesh = group(f'<vertices>{group(vertices)}</vertices>') + group(f'<triangles>{group(triangles)}</triangles>')
    return group(f'<object id="{object_id}" type="model">{group(f"<mesh>{mesh}</mesh>")}</object>')


def item(object_id, x):
    return f'<item objectid="{object_id}" transform="1 0 0 0 1 0 0 0 1 {x} 50 0" printable="1"/>'


def write_unknown_elements(name):
    declaration = '<?xml version="1.0" encoding="UTF-8"?>\n'
    model = (
        declaration
        + '<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"'
        + ' xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" requiredextensions="p">\n'
    )
    component = group(
        '<component p:path="/3D/Objects/part_1.model" objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>'
    )
    assembly = group(f'<object id="2" type="model">{group(f"<components>{component}</components>")}</object>')

    def relationship(target):
        return (
            declaration
            + '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
            + f'<Relationship Target="{target}" Id="rel-1"'
            + ' Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>\n'
        )

    files = {
        '[Content_Types].xml': declaration
        + '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
        + '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
        + '<Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>'
        + '</Types>\n',
        '_rels/.rels': relationship('/3D/3dmodel.model'),
        '3D/3dmodel.model': model
        + '<metadata name="Application">BambuStudio-02.02.00.00</metadata>\n'
        + '<metadata name="BambuStudio:3mfVersion">1</metadata>\n'
        + f'<resources>{assembly}{tetrahedron(3, 20, 8, 6)}</resources>\n'
        + f'<build>{group(item(2, 50) + item(3, 90))}</build>\n</model>\n',
        '3D/_rels/3dmodel.model.rels': relationship('/3D/Objects/part_1.model'),
        '3D/Objects/part_1.model': model
        + f'<resources>{tetrahedron(1, 10, 12, 14)}</resources>\n<build/>\n</model>\n',
    }
    with zipfile.ZipFile(ROOT / name, 'w') as archive:
        for path, text in files.items():
            archive.writestr(zipfile.ZipInfo(path), text, zipfile.ZIP_DEFLATED)


def main():
    records = load_records()

    flipped = [list(record) for record in records]
    for record in flipped:
        flip_winding(record)
    write_stl('cube10-flipped.stl', flipped)

    degenerate = [list(record) for record in records]
    degenerate[0][9:12] = degenerate[0][3:6]
    write_stl('cube10-degenerate.stl', degenerate)

    write_stl('cube10-open.stl', records[1:])

    write_unknown_elements('unknown-elements.3mf')


if __name__ == '__main__':
    main()
