#!/usr/bin/env python3
"""Writes the Align-Z probe fixture from align-front-two-objects.3mf.

State (what the GUI saves after unchecking "Auto Drop" for the selection,
MenuFactory::append_menu_item_set_auto_drop GUI_Factories.cpp:2670-2691 ->
Selection::set_auto_drop Selection.cpp:658-676, then lowering the objects
with do_move's re-grounding skipped while auto_drop is false,
GLCanvas3D.cpp:5768):

- Metadata/model_settings.config object auto_drop="0" (the 2.5 carrier:
  store writes it at bbs_3mf.cpp:8313, load prefers it over the legacy
  build-item attribute, bbs_3mf.cpp:2263-2270) plus legacy build-item
  auto_drop="0".
- object 0 offset (60, 50, -2): mesh z -6..6 -> bed z -8..4 (sunk).
- object 1 offset (180, 80, -4): bed z -10..2 (sunk deeper).

Every object touches or sinks below the bed in the control and in both
aligned states (align-bottom: both -10..2; align-top: both -8..4), so all
three states slice; a floating object would fail the whole-model slice
with an empty first layer (GCode.cpp:2400-2402, as the Drop premise control
recorded). Expected displacements: align-bottom object 0 (0,0,-2);
align-top object 1 (0,0,+2).

Usage: align-z-fixture.py <align-front-two-objects.3mf> <align-z-two-objects.3mf>
"""
import sys, zipfile

GROUNDED0 = 'transform="1 0 0 0 1 0 0 0 1 60 50 6" printable="1"/>'
SUNK0 = 'transform="1 0 0 0 1 0 0 0 1 60 50 -2" printable="1" auto_drop="0"/>'
GROUNDED1 = 'transform="1 0 0 0 1 0 0 0 1 180 80 6" printable="1"/>'
SUNK1 = 'transform="1 0 0 0 1 0 0 0 1 180 80 -4" printable="1" auto_drop="0"/>'


def main():
    src, dst = sys.argv[1], sys.argv[2]
    zin = zipfile.ZipFile(src); zout = zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED)
    for item in zin.infolist():
        data = zin.read(item.filename)
        if item.filename == "3D/3dmodel.model":
            text = data.decode(); assert GROUNDED0 in text and GROUNDED1 in text
            data = text.replace(GROUNDED1, SUNK1).replace(GROUNDED0, SUNK0).encode()
        elif item.filename == "Metadata/model_settings.config":
            text = data.decode()
            for oid in ("2", "3"):
                old = f'<object id="{oid}" auto_drop="1">'
                assert old in text, old
                text = text.replace(old, f'<object id="{oid}" auto_drop="0">')
            data = text.encode()
        zout.writestr(item, data)
    zout.close(); zin.close(); print(f"wrote {dst}")


if __name__ == "__main__": main()
