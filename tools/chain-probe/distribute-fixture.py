#!/usr/bin/env python3
"""Writes the Distribute probe fixture: the center-offcenter fixture (one
cut-prism object at (60,50,6)) with two more identical objects added at
(90,95,6) and (180,110,6) on the same plate.

Mesh spans x -5..45, y -7..7, z -6..6 relative to the instance offset, so
bbox centres are offset+(20,0,0): A(80,50), B(110,95), C(200,110).
Distribute X: sorted centres 80/110/200 -> interior B target 140 (+30,0,0).
Distribute Y: sorted centres 50/95/110 -> interior B target 80 (0,-15,0).
Endpoints never move. Bbox Y ranges (43..57 / 88..102 / 103..117) are
disjoint before and after both actions.

Usage: distribute-fixture.py <center-offcenter.3mf> <distribute-three-objects.3mf> [<distribute-three-objects-two-plates.3mf>]

With the third argument, also writes the two-plate variant: the same
three objects, with the third object's model_instance moved into a
second <plate> (plater_id 2) in Metadata/model_settings.config, for
the cross-plate distribute witness.
"""
import copy
import sys
import zipfile

FIRST_ITEM = '<item objectid="2" p:UUID="00000002-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 60 50 6" printable="1"/>'
SECOND_ITEM = '<item objectid="3" p:UUID="00000003-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 90 95 6" printable="1"/>'
THIRD_ITEM = '<item objectid="4" p:UUID="00000004-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 180 110 6" printable="1"/>'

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
THIRD_OBJECT_BLOCK = """  <object id="4" p:UUID="00000004-61cb-4c03-9d28-80fed5dfa1dc" type="model">
   <components>
    <component p:path="/3D/Objects/cut-prism.stl_1.model" objectid="1" p:UUID="00040000-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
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
THIRD_MODEL_INSTANCE = """    <model_instance>
      <metadata key="object_id" value="4"/>
      <metadata key="instance_id" value="0"/>
      <metadata key="identify_id" value="24"/>
    </model_instance>"""


def edit_settings(text: str) -> str:
    start = text.index('<object id="2"')
    end = text.index("</object>", start) + len("</object>")
    block = text[start:end]
    assert '<object id="3"' not in text
    second = block.replace('<object id="2"', '<object id="3"', 1)
    third = block.replace('<object id="2"', '<object id="4"', 1)
    text = text[:end] + "\n  " + second + "\n  " + third + text[end:]
    assert MODEL_INSTANCE in text, "plate model instance not found"
    return text.replace(
        MODEL_INSTANCE,
        MODEL_INSTANCE + "\n" + SECOND_MODEL_INSTANCE + "\n" + THIRD_MODEL_INSTANCE,
    )


def edit_settings_two_plates(text: str) -> str:
    text = edit_settings(text)
    assert THIRD_MODEL_INSTANCE in text, "third plate model instance not found"
    text = text.replace("\n" + THIRD_MODEL_INSTANCE, "")
    second_plate = (
        '  <plate>\n    <metadata key="plater_id" value="2"/>\n'
        '    <metadata key="plater_name" value=""/>\n    <metadata key="locked" value="false"/>\n'
        + THIRD_MODEL_INSTANCE
        + "\n  </plate>\n"
    )
    assert "  </plate>\n  <assemble>" in text, "plate close before assemble not found"
    return text.replace("  </plate>\n  <assemble>", "  </plate>\n" + second_plate + "  <assemble>")


def main() -> None:
    src, dst = sys.argv[1], sys.argv[2]
    two_plates_dst = sys.argv[3] if len(sys.argv) > 3 else None
    zin = zipfile.ZipFile(src)
    zout = zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED)
    zout_two = zipfile.ZipFile(two_plates_dst, "w", zipfile.ZIP_DEFLATED) if two_plates_dst else None
    for item in zin.infolist():
        data = zin.read(item.filename)
        if item.filename == "3D/3dmodel.model":
            text = data.decode()
            assert OBJECT_BLOCK in text, "first assemblage object not found"
            assert FIRST_ITEM in text, "first build item not found"
            text = text.replace(
                OBJECT_BLOCK,
                OBJECT_BLOCK + "\n" + SECOND_OBJECT_BLOCK + "\n" + THIRD_OBJECT_BLOCK,
            )
            text = text.replace(FIRST_ITEM, FIRST_ITEM + "\n  " + SECOND_ITEM + "\n  " + THIRD_ITEM)
            data = text.encode()
        elif item.filename == "Metadata/model_settings.config":
            if zout_two is not None:
                zout_two.writestr(copy.copy(item), edit_settings_two_plates(data.decode()).encode())
            data = edit_settings(data.decode()).encode()
        zout.writestr(copy.copy(item), data)
        if zout_two is not None and item.filename != "Metadata/model_settings.config":
            zout_two.writestr(copy.copy(item), data)
    zout.close()
    if zout_two is not None:
        zout_two.close()
        print(f"wrote {two_plates_dst}")
    zin.close()
    print(f"wrote {dst}")


if __name__ == "__main__":
    main()
