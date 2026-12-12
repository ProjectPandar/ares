#!/usr/bin/env python3
"""Writes the Printable/Auto-Drop probe fixtures from the tracked grounded
two-object fixture (align-front-two-objects.3mf: two cut-prism objects,
build items at (80,50,6) and (200,80,6), mesh z -6..6, on the bed).

Outputs, in the directory given as argv[2]:
- printable-auto-drop-floating-one.3mf: one object (id 2), its instance
  lifted to z=26 (bed z 20..32) and auto_drop="0" in its model_settings
  object section — the state the GUI saves after Auto Drop is unchecked
  and the Object Manipulation Z position is set
  (ObjectList::toggle_auto_drop, GUI_ObjectList.cpp:7229-7266;
  change_position_value moves the instance and do_move's re-grounding is
  skipped while auto_drop is false). The model_settings metadata is the
  carrier Native reads first (bbs_3mf.cpp:4502, applied at :2263-2270).
- printable-auto-drop-floating-two.3mf: both objects lifted to z=26 with
  auto_drop="0" in both model_settings sections.
- printable-auto-drop-unprintable-first.3mf: the first build item has
  printable="0", the second printable="1".
- printable-auto-drop-two-instance.3mf: one object (id 2) with two build
  items, at (80,50,6) and (200,80,6); the second object is removed from
  the model, the build items and model_settings.

Usage: printable-auto-drop-fixture.py <align-front-two-objects.3mf> <outdir>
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
SETTINGS4 = re.compile(r'\n  <object id="4" auto_drop="1">.*?\n  </object>', re.S)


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


def floating_one_model(text):
    assert ITEM1 in text
    text = drop_object4_model(text).replace(ITEM1, ITEM1.replace("80 50 6", "80 50 26"))
    assert ("  " + ITEM2 + "\n") in text
    return text.replace("  " + ITEM2 + "\n", "")


def floating_one_settings(text):
    assert text.count('<object id="2" auto_drop="1">') == 1
    return drop_object4_settings(text).replace('<object id="2" auto_drop="1">', '<object id="2" auto_drop="0">')


def floating_two_model(text):
    assert ITEM1 in text and ITEM2 in text
    text = text.replace(ITEM1, ITEM1.replace("80 50 6", "80 50 26"))
    return text.replace(ITEM2, ITEM2.replace("200 80 6", "200 80 26"))


def floating_two_settings(text):
    assert text.count('auto_drop="1"') == 2
    return text.replace('auto_drop="1"', 'auto_drop="0"')


def unprintable_first_model(text):
    assert text.count(ITEM1) == 1
    return text.replace(ITEM1, ITEM1.replace('printable="1"', 'printable="0"'))


def two_instance_model(text):
    assert ITEM1 in text and ITEM2 in text
    second = ITEM1.replace(
        "00000002-b1ec-4553-aec9-835e5b724bb4", "00000004-b1ec-4553-aec9-835e5b724bb4"
    ).replace("80 50 6", "200 80 6")
    return drop_object4_model(text).replace(ITEM2, second)


def main():
    src, outdir = sys.argv[1], sys.argv[2]
    os.makedirs(outdir, exist_ok=True)
    zin = zipfile.ZipFile(src)
    entries = [(item, zin.read(item.filename)) for item in zin.infolist()]
    write_variant(
        entries,
        os.path.join(outdir, "printable-auto-drop-floating-one.3mf"),
        {MODEL: floating_one_model, SETTINGS: floating_one_settings},
    )
    write_variant(
        entries,
        os.path.join(outdir, "printable-auto-drop-floating-two.3mf"),
        {MODEL: floating_two_model, SETTINGS: floating_two_settings},
    )
    write_variant(
        entries,
        os.path.join(outdir, "printable-auto-drop-unprintable-first.3mf"),
        {MODEL: unprintable_first_model},
    )
    write_variant(
        entries,
        os.path.join(outdir, "printable-auto-drop-two-instance.3mf"),
        {MODEL: two_instance_model, SETTINGS: drop_object4_settings},
    )
    zin.close()


if __name__ == "__main__":
    main()
