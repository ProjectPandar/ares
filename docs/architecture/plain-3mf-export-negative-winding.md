# Apply indexed winding correction to plain 3MF export

Reference: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

`Model::read_from_file` (`src/libslic3r/Model.cpp:467–472`) loads generic 3MF
with `load_bbs_3mf`; `read_from_archive` (`:522–543`) uses that same loader
for non-Prusa archives in the GUI. `Format/bbs_3mf.cpp:5517–5569` builds an
indexed `TriangleMesh`. `TriangleMesh.cpp:61–69,1479–1498` computes signed
volume in source triangle order around the first indexed vertex. If the
sum is strictly negative, the loader flips each triangle by swapping
slots 1 and 2 (`TriangleMesh.cpp:377–381,752–755`). This is not STL's
ADMesh repair: it does not weld, reorder, delete, fill, or repair local
winding. A negative signed sum also triggers this flip for an open mesh.

`crates/ares-core/src/project/load/mesh_prepare.rs` already implements the
indexed rule for ordinary project loading. The unsliced plain 3MF exporter
(`project/export/geometry.rs::plain`) loads those indexed arrays directly
and omits the rule. Have both paths call the same indexed rule before
centering; do not duplicate the accumulation. Preserve the strict `< 0.0`
comparison and leave all vertices, triangle order and other fields intact.
Use the rule only for the previously admitted plain 3MF inputs. No change
to affine or metadata admission, transforms, centering, OBJ/STL import,
standalone STL export, or the saved/sliced project routes.

## Verification

Produce metadata-free millimetre 3MFs with one indexed 10 mm cube and one
build item. Test closed inward and open inward (remove zero-based facet
11) against closed outward, translated closed outward, one reversed facet
with an overall positive sum, and that same positive case with a
repeated-index final facet. Flip the two inward inputs by exchanging slots
1 and 2 of every authored triangle so they exercise the global rule.

Run real unsliced `--export-3mf` with `--arrange 0 --orient 0` and the same
flattened machine, process and filament presets in official Native,
seeded Qhull 8.0.2 Native, and Ares. Require successful exports and compare
the complete unmodified `3D/Objects/model_1.model` member against live
Native. Confirm that the open witness has 11 triangles and the other
cases have 12; counts alone do not establish parity. Before the fix, only
the two inward witnesses differ, starting at byte 809 in both lanes.
