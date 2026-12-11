"""CLI --info cube10 variants; inputs only, no Native output is read or embedded.

Run from repo root. Derives flipped-winding, degenerate-facet, and open-mesh
binary STLs from tests/parity/cube10.stl and writes them next to this script.
"""
import struct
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


if __name__ == '__main__':
    main()
