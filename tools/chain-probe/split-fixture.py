#!/usr/bin/env python3
import copy
import sys
import zipfile
import xml.etree.ElementTree as ET

base, output = sys.argv[1:3]
core = "http://schemas.microsoft.com/3dmanufacturing/core/2015/02"
production = "http://schemas.microsoft.com/3dmanufacturing/production/2015/06"
ET.register_namespace("", core)
ET.register_namespace("p", production)

with zipfile.ZipFile(base) as source:
    entries = {info.filename: source.read(info.filename) for info in source.infolist()}

mesh_paths = [name for name in entries if name.startswith("3D/Objects/") and name.endswith(".model")]
if len(mesh_paths) != 1:
    raise SystemExit("fixture must contain exactly one mesh model resource")
mesh_path = mesh_paths[0]
root = ET.fromstring(entries[mesh_path])
vertices = root.find(f"{{{core}}}resources/{{{core}}}object/{{{core}}}mesh/{{{core}}}vertices")
triangles = root.find(f"{{{core}}}resources/{{{core}}}object/{{{core}}}mesh/{{{core}}}triangles")
if vertices is None or triangles is None:
    raise SystemExit("fixture mesh is missing vertices or triangles")

original_vertices = [copy.deepcopy(vertex) for vertex in vertices]
original_triangles = [copy.deepcopy(triangle) for triangle in triangles]
for x_offset in (20.0, 40.0):
    base_index = len(vertices)
    for vertex in original_vertices:
        moved = copy.deepcopy(vertex)
        moved.set("x", str(float(moved.get("x")) + x_offset))
        vertices.append(moved)
    for triangle in original_triangles:
        copied = copy.deepcopy(triangle)
        for key in ("v1", "v2", "v3"):
            copied.set(key, str(int(copied.get(key)) + base_index))
        triangles.append(copied)

entries[mesh_path] = ET.tostring(root, encoding="utf-8", xml_declaration=True)
with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as target:
    for name, data in entries.items():
        target.writestr(name, data)
