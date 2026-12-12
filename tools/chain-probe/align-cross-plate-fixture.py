"""Writes the cross-plate probe fixture: the committed align-front
two-object fixture (instance offsets (80, 50, 6) and (200, 80, 6);
mesh bbox x 55..105 / 175..225, y 43..57 / 73..87, z 0..12) with the
second object's model_instance moved into a second plate
(plater_id 2) in Metadata/model_settings.config — the same plate
split the distribute two-plate fixture uses. Object 0 sits on
plate 1, object 1 on plate 2.

Usage: align-cross-plate-fixture.py <align-front-two-objects.3mf> <align-cross-plate-two-objects.3mf>
"""
import sys
import zipfile

src, dst = sys.argv[1], sys.argv[2]
zin = zipfile.ZipFile(src)
zout = zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED)
SPLIT = """    <model_instance>
      <metadata key="object_id" value="4"/>"""
INSERT = """  </plate>
  <plate>
    <metadata key="plater_id" value="2"/>
    <metadata key="plater_name" value=""/>
    <metadata key="locked" value="false"/>
    <model_instance>
      <metadata key="object_id" value="4"/>"""
for item in zin.infolist():
    data = zin.read(item.filename)
    if item.filename == "Metadata/model_settings.config":
        text = data.decode()
        assert text.count("<plate>") == 1 and SPLIT in text, "expected one plate with object 4 instance"
        data = text.replace(SPLIT, INSERT, 1).encode()
    zout.writestr(item, data)
zout.close()
zin.close()
print(f"wrote {dst}")
