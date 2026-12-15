# Face order after separating closed shells

OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` repairs
one unit at a time. A closed soup can separate into several shells when
orientation assigns distinct vertices to fans around a shared edge.

## Source and scope

In `src/libslic3r/MeshRepair.cpp`, `take_closed_shells` extracts intact
parts before cleaning (340–364, 1081–1087). Each connected part of the
remaining closed soup forms a unit (974–1017). Within a unit,
`repair_unit` orients the faces, splits fans and sends a closed mesh
to `split_shells` (561–579, 1028–1072).

`split_shells` (302–336) retains the first component with the greatest
face count. It copies the others in component order, visiting their faces
in increasing slot order. Removing the copied faces leaves gaps in the
retained mesh. CGAL 6.2.1 `Surface_mesh/Surface_mesh.h:2642–2659` fills
each gap from the last live face until the two scans meet. The retained
shell comes first. Only then does repair resolve shell direction and
removal and write the modified mesh (1103–1113, 1117–1145, 1164–1179).

In `crates/ares-core/src/project/export_stl/repair`, share
`planar::compact_largest` with `orient::orient_faces` for closed fan
splits. Count slots within each cleaned unit, even when units alternate
in the input. Carry the original face indices through classification and
`classified_faces` so each triangle keeps its source group. Preserve
closed takes, winding choices and the existing path for holes.

Vertex compaction, additional fan splitting, recycling removed slots
during insertion and changes to which meshes can be repaired are outside
this scope.

## Saved export checks

A stable filter changes triangle order. Using global face slots can
also move faces between independent parts. Compare a live OrcaSlicer
resave of each fixture in `tests/parity/mesh-edge-pairing` with both
implementations of `--repair`. For `shared-interleaved.3mf`,
`shared-rotated.3mf` and `six-rotated.3mf`, check file names and all
binary STL bytes for both `--export-stl` and `--export-stls`. For the
two rotated inputs also compare every `--export-3mf` member name and
uncompressed byte in order. The interleaved input additionally needs
vertex renumbering for indexed export.
