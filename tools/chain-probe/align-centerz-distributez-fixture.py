#!/usr/bin/env python3
"""Writes the CENTER_Z / DISTRIBUTE_Z probe fixture from the Distribute
three-object fixture (distribute-three-objects.3mf, itself generated from
tests/parity/planar-cut/center-offcenter.3mf by distribute-fixture.py).

State (what the GUI saves after unchecking "Auto Drop" for the selection,
MenuFactory::append_menu_item_set_auto_drop GUI_Factories.cpp:2670-2691 ->
Selection::set_auto_drop Selection.cpp:658-676, then moving the objects in Z
with do_move's re-grounding skipped while auto_drop is false,
GLCanvas3D.cpp:5768):

- Metadata/model_settings.config object auto_drop="0" on ids 2/3/4 (the 2.5
  carrier: store writes it at bbs_3mf.cpp:8313, load prefers it over the
  legacy build-item attribute, bbs_3mf.cpp:2263-2270) plus legacy build-item
  auto_drop="0".
- Instance Z offsets 4 / -3 / -5 (mesh z -6..6, so bed z ranges
  -2..10 / -9..3 / -11..1, centres 4 / -3 / -5). X/Y offsets stay
  (60,50) / (90,95) / (180,110): Y ranges 43..57 / 88..102 / 103..117 are
  disjoint before and after both actions.

Expected:
- align-center-z: selection bbox z -11..10, centre -0.5; displacements
  (0,0,-4.5) / (0,0,+2.5) / (0,0,+4.5); all ending at bed -6.5..5.5.
- distribute-z: sorted centres -5 / -3 / 4, interval 4.5, interior
  (object 1) target -0.5, displacement (0,0,+2.5); endpoints (0,0,0).

Every object intersects the bed (max z > 0) in the control and in both
resulting states, so all three states slice whole-model (a floating or
fully-sunk object fails the whole-model slice, as the Align-Z premise
recorded).

Usage: align-centerz-distributez-fixture.py <distribute-three-objects.3mf> <align-centerz-distributez-three-objects.3mf>
"""
import sys
import zipfile

REPLACEMENTS = [
    ('transform="1 0 0 0 1 0 0 0 1 60 50 6" printable="1"/>',
     'transform="1 0 0 0 1 0 0 0 1 60 50 4" printable="1" auto_drop="0"/>'),
    ('transform="1 0 0 0 1 0 0 0 1 90 95 6" printable="1"/>',
     'transform="1 0 0 0 1 0 0 0 1 90 95 -3" printable="1" auto_drop="0"/>'),
    ('transform="1 0 0 0 1 0 0 0 1 180 110 6" printable="1"/>',
     'transform="1 0 0 0 1 0 0 0 1 180 110 -5" printable="1" auto_drop="0"/>'),
]


def main() -> None:
    src, dst = sys.argv[1], sys.argv[2]
    zin = zipfile.ZipFile(src)
    zout = zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED)
    for item in zin.infolist():
        data = zin.read(item.filename)
        if item.filename == "3D/3dmodel.model":
            text = data.decode()
            for old, new in REPLACEMENTS:
                assert old in text, old
                text = text.replace(old, new)
            data = text.encode()
        elif item.filename == "Metadata/model_settings.config":
            text = data.decode()
            for oid in ("2", "3", "4"):
                old = f'<object id="{oid}" auto_drop="1">'
                assert old in text, old
                text = text.replace(old, f'<object id="{oid}" auto_drop="0">')
            data = text.encode()
        zout.writestr(item, data)
    zout.close()
    zin.close()
    print(f"wrote {dst}")


if __name__ == "__main__":
    main()
