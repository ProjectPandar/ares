#!/usr/bin/env python3
"""Writes the align-to-plate single-instance fixture: the Align-front
two-object fixture with its second object (id 4) removed from the
model, the build items, the plate listing and the settings, plus its
mesh part file. The remaining first object sits at the same place
(60, 50, 6), so aligning the lone instance to the plate moves it by
the same shared displacements the two-object probe measures while
the selection align refuses a single instance.

The committed fixture
tests/parity/planar-cut/align-to-plate-one-object.3mf is this
generated archive in full.

Usage: align-to-plate-fixture.py <two-objects.3mf> <one-object.3mf>
"""
import re
import sys
import zipfile

SECOND_PART = "3D/Objects/cut-prism.stl_3.model"


def without_second_object(xml: str, pattern: str) -> str:
    out, count = re.subn(pattern, "", xml, flags=re.S)
    if count != 1:
        raise SystemExit(f"expected one match for {pattern!r}, got {count}")
    return out


def main() -> None:
    source, dest = sys.argv[1], sys.argv[2]
    with zipfile.ZipFile(source) as zin:
        entries = {name: zin.read(name) for name in zin.namelist()}

    model = entries["3D/3dmodel.model"].decode()
    model = without_second_object(model, r'\n  <object id="4" .*?</object>')
    model = without_second_object(model, r'\n  <item objectid="4"[^>]*/>')
    entries["3D/3dmodel.model"] = model.encode()

    settings = entries["Metadata/model_settings.config"].decode()
    settings = without_second_object(settings, r'\n  <object id="4" .*?\n  </object>')
    settings = without_second_object(
        settings,
        r'\n    <model_instance>\n      <metadata key="object_id" value="4"/>.*?\n    </model_instance>',
    )
    entries["Metadata/model_settings.config"] = settings.encode()

    rels = entries["3D/_rels/3dmodel.model.rels"].decode()
    rels = without_second_object(
        rels, r'\n <Relationship Target="/3D/Objects/cut-prism\.stl_3\.model"[^>]*/>'
    )
    entries["3D/_rels/3dmodel.model.rels"] = rels.encode()

    if SECOND_PART not in entries:
        raise SystemExit(f"{SECOND_PART} missing from the two-object fixture")
    del entries[SECOND_PART]

    with zipfile.ZipFile(dest, "w", zipfile.ZIP_DEFLATED) as zout:
        for name, data in entries.items():
            zout.writestr(name, data)


if __name__ == "__main__":
    main()
