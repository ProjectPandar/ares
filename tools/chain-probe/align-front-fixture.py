#!/usr/bin/env python3
"""Writes the Align-front probe fixture: the center-offcenter fixture (one
cut-prism object at (60,50,6)) with a second identical object added at
(180,80,6) on the same plate, so aligning the two-object selection
to the front moves the second object by (0, -30, 0).

The committed fixture tests/parity/planar-cut/align-front-two-objects.3mf is
this generated archive's Native resave (loaded and stored through
store_bbs_3mf): probe-verified to the identical model, with saved items
80 50 6 / 200 80 6.

Usage: align-front-fixture.py <center-offcenter.3mf> <two-objects.3mf>
"""
import sys
import zipfile

FIRST_ITEM = '<item objectid="2" p:UUID="00000002-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 60 50 6" printable="1"/>'
SECOND_ITEM = '<item objectid="3" p:UUID="00000003-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 180 80 6" printable="1"/>'

OBJECT_BLOCK = """  <object id="2" p:UUID="00000001-61cb-4c03-9d28-80fed5dfa1dc" type="model">
   <components>
    <component p:path="/3D/Objects/cut-prism.stl_1.model" objectid="1" p:UUID="00010000-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
   </components>
  </object>"""
SECOND_OBJECT_BLOCK = """  <object id="3" p:UUID="00000003-61cb-4c03-9d28-80fed5dfa1dc" type="model">
   <components>
    <component p:path="/3D/Objects/cut-prism.stl_1.model" objectid="1" p:UUID="00030000-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
   </components>
  </object>"""

MODEL_INSTANCE = """    <model_instance>
      <metadata key="object_id" value="2"/>
      <metadata key="instance_id" value="0"/>
      <metadata key="identify_id" value="22"/>
    </model_instance>"""
SECOND_MODEL_INSTANCE = """    <model_instance>
      <metadata key="object_id" value="3"/>
      <metadata key="instance_id" value="0"/>
      <metadata key="identify_id" value="23"/>
    </model_instance>"""


def edit_settings(text: str) -> str:
    start = text.index('<object id="2"')
    end = text.index("</object>", start) + len("</object>")
    block = text[start:end]
    assert '<object id="3"' not in text
    second = block.replace('<object id="2"', '<object id="3"', 1)
    text = text[:end] + "\n  " + second + text[end:]
    assert MODEL_INSTANCE in text, "plate model instance not found"
    return text.replace(MODEL_INSTANCE, MODEL_INSTANCE + "\n" + SECOND_MODEL_INSTANCE)


def main() -> None:
    src, dst = sys.argv[1], sys.argv[2]
    zin = zipfile.ZipFile(src)
    zout = zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED)
    for item in zin.infolist():
        data = zin.read(item.filename)
        if item.filename == "3D/3dmodel.model":
            text = data.decode()
            assert OBJECT_BLOCK in text, "first assemblage object not found"
            assert FIRST_ITEM in text, "first build item not found"
            text = text.replace(OBJECT_BLOCK, OBJECT_BLOCK + "\n" + SECOND_OBJECT_BLOCK)
            text = text.replace(FIRST_ITEM, FIRST_ITEM + "\n  " + SECOND_ITEM)
            data = text.encode()
        elif item.filename == "Metadata/model_settings.config":
            data = edit_settings(data.decode()).encode()
        zout.writestr(item, data)
    zout.close()
    zin.close()
    print(f"wrote {dst}")


if __name__ == "__main__":
    main()
