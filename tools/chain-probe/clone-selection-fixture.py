#!/usr/bin/env python3
"""Writes the Clone selection probe fixtures.

Sources:
- the tracked grounded two-object fixture (align-front-two-objects.3mf:
  two cut-prism objects, build items at (80,50,6) and (200,80,6), mesh
  z -6..6, on the bed) for the single, two-instance, multi-volume and
  configured variants;
- the same fixture's single-object variant with paint_color
  attributes grafted onto its mesh triangles for the painted variant
  (its project config stays complete, unlike the painted-beam
  fixtures' partial configs whose config dumps compose differently).

Outputs, in the directory given as argv[2]:
- clone-single.3mf: object 2 only, one instance at (80,50,6).
- clone-two-instance.3mf: object 2 with two build items, at (80,50,6)
  and (200,80,6).
- clone-multivolume.3mf: object 2 only, with a second component on the
  prism mesh (offset x+10) carried as a negative part in its
  model_settings section (subtype="negative_part", the carrier
  bbs_3mf reads the volume type from).
- clone-configured.3mf: clone-single plus per-object config metadata
  (wall_loops, sparse_infill_density) in object 2's model_settings
  section.
- clone-painted.3mf: clone-single with `paint_color` attributes on
  its first mesh triangles (the carrier `bbs_3mf` reads MMU
  segmentation painting from), so painted and unpainted copies slice
  differently while the project config stays the complete one the
  other variants share.

Usage: clone-selection-fixture.py <align-front-two-objects.3mf> <outdir>

The committed fixtures are these archives' Native resaves (official
clone-selection probe control mode; store_bbs_3mf is the GUI Save
Project writer), probe-verified to the identical model.
"""
import os
import re
import sys
import zipfile

MODEL = "3D/3dmodel.model"
SETTINGS = "Metadata/model_settings.config"
ITEM1 = '<item objectid="2" p:UUID="00000002-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 80 50 6" printable="1"/>'
ITEM2 = '<item objectid="4" p:UUID="00000004-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 200 80 6" printable="1"/>'
OBJECT4_BLOCK = """  <object id="4" p:UUID="00000003-61cb-4c03-9d28-80fed5dfa1dc" type="model">
   <components>
    <component p:path="/3D/Objects/cut-prism.stl_3.model" objectid="3" p:UUID="00030000-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
   </components>
  </object>
"""
COMPONENT1 = '<component p:path="/3D/Objects/cut-prism.stl_1.model" objectid="1" p:UUID="00010000-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>'
NEG_COMPONENT = '<component p:path="/3D/Objects/cut-prism.stl_3.model" objectid="3" transform="1 0 0 0 1 0 0 0 1 10 0 0"/>'
SETTINGS4 = re.compile(r'\n  <object id="4" auto_drop="1">.*?\n  </object>', re.S)
NEG_PART = (
    '  <part id="3" subtype="negative_part">'
    '<metadata key="name" value="cut-prism.stl"/>'
    '<metadata key="matrix" value="1 0 0 10 0 1 0 0 0 0 1 0 0 0 0 1"/>'
    '</part>\n'
)
EXTRUDER_LINE = '    <metadata key="extruder" value="1"/>\n'


def write_variant(entries, dst, transforms):
    zout = zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED)
    for item, data in entries:
        transform = transforms.get(item.filename)
        if transform is not None:
            data = transform(data.decode()).encode()
        zout.writestr(item, data)
    zout.close()
    print(f"wrote {dst}")


def drop_object4_model(text):
    assert OBJECT4_BLOCK in text and ITEM2 in text
    return text.replace(OBJECT4_BLOCK, "")


def drop_object4_settings(text):
    text, count = SETTINGS4.subn("", text)
    assert count == 1, "object 4 model_settings section not found once"
    return text


def drop_item2_model(text):
    assert ("  " + ITEM2 + "\n") in text
    return text.replace("  " + ITEM2 + "\n", "")


def single_model(text):
    return drop_item2_model(drop_object4_model(text))


def two_instance_model(text):
    assert ITEM1 in text and ITEM2 in text
    second = ITEM1.replace(
        "00000002-b1ec-4553-aec9-835e5b724bb4", "00000004-b1ec-4553-aec9-835e5b724bb4"
    ).replace("80 50 6", "200 80 6")
    return drop_object4_model(text).replace(ITEM2, second)


def multivolume_model(text):
    text = single_model(text)
    assert COMPONENT1 in text
    return text.replace(COMPONENT1, COMPONENT1 + "\n    " + NEG_COMPONENT, 1)


def multivolume_settings(text):
    text = drop_object4_settings(text)
    # Insert the negative part after object 2's (only) part element.
    anchor = "    </part>\n"
    assert text.count(anchor) == 1, "object 2 part anchor not found once"
    return text.replace(anchor, anchor + NEG_PART, 1)


def configured_settings(text):
    text = drop_object4_settings(text)
    assert text.count(EXTRUDER_LINE) == 1, "object 2 extruder metadata not found once"
    add = (
        '    <metadata key="wall_loops" value="3"/>\n'
        '    <metadata key="sparse_infill_density" value="40%"/>\n'
    )
    return text.replace(EXTRUDER_LINE, EXTRUDER_LINE + add, 1)


def painted_mesh(text):
    # Graft MMU segmentation painting onto the first triangles: the
    # paint_color attribute bbs_3mf loads (values as the painted-beam
    # fixtures carry them).
    triangles = list(re.finditer(r'<triangle v1="\d+" v2="\d+" v3="\d+"/>', text))
    assert len(triangles) >= 4, "mesh triangles not found"
    out = text
    for match, value in zip(reversed(triangles[:4]), ('8', '8', '4', '4')):
        painted = match.group(0)[:-2] + f' paint_color="{value}"/>'
        out = out[:match.start()] + painted + out[match.end():]
    return out


def main():
    src, outdir = sys.argv[1], sys.argv[2]
    os.makedirs(outdir, exist_ok=True)
    zin = zipfile.ZipFile(src)
    entries = [(item, zin.read(item.filename)) for item in zin.infolist()]
    zin.close()
    write_variant(
        entries,
        os.path.join(outdir, "clone-single.3mf"),
        {MODEL: single_model, SETTINGS: drop_object4_settings},
    )
    write_variant(
        entries,
        os.path.join(outdir, "clone-two-instance.3mf"),
        {MODEL: two_instance_model, SETTINGS: drop_object4_settings},
    )
    write_variant(
        entries,
        os.path.join(outdir, "clone-multivolume.3mf"),
        {MODEL: multivolume_model, SETTINGS: multivolume_settings},
    )
    write_variant(
        entries,
        os.path.join(outdir, "clone-configured.3mf"),
        {MODEL: single_model, SETTINGS: configured_settings},
    )
    write_variant(
        entries,
        os.path.join(outdir, "clone-painted.3mf"),
        {MODEL: single_model, SETTINGS: drop_object4_settings, "3D/Objects/cut-prism.stl_1.model": painted_mesh},
    )


if __name__ == "__main__":
    main()
