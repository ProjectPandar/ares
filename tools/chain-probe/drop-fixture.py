#!/usr/bin/env python3
"""Writes the Drop probe fixture: the split fixture with its build-item
instance translation lifted from z=6 to z=26 and no auto_drop attribute.

That is the state the GUI saves after Auto Drop is unchecked and the Object
Manipulation Z position is set to 26: change_position_value moves the
instance, do_move's re-grounding is skipped while auto_drop is false
(GLCanvas3D.cpp:5768), and the save omits auto_drop. The mesh spans
z -6..6, so the object floats at bed z 20..32.

Usage: drop-fixture.py <split-disconnected.3mf> <drop-lifted.3mf>
"""
import sys
import zipfile

GROUNDED = 'transform="1 0 0 0 1 0 0 0 1 135.5 136 6" printable="1"'
LIFTED = 'transform="1 0 0 0 1 0 0 0 1 135.5 136 26" printable="1"'
AUTO_DROP = ' auto_drop="1"'
AUTO_DROP_OFF = ' auto_drop="0"'


def main() -> None:
    src, dst = sys.argv[1], sys.argv[2]
    zin = zipfile.ZipFile(src)
    zout = zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED)
    for item in zin.infolist():
        data = zin.read(item.filename)
        if item.filename == "3D/3dmodel.model":
            text = data.decode()
            assert GROUNDED in text, "grounded build item not found"
            data = text.replace(GROUNDED, LIFTED).replace(AUTO_DROP, AUTO_DROP_OFF).encode()
        zout.writestr(item, data)
    zout.close()
    zin.close()
    print(f"wrote {dst}")


if __name__ == "__main__":
    main()
