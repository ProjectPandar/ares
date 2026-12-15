# Raw STL export after mesh repair

## Per-volume result

For each volume, `OrcaSlicer.cpp:5246-5258` invokes `ModelVolume::repair`.
The latter works on a copy and replaces the mesh only after successful
modification (`Model.cpp:3029-3048`). A failed volume produces a warning.
The action continues with its original mesh and still repairs the next
volume. At the default log level the warning adds nothing to stderr.
With `--debug 2` Native logs the object, volume and reason.

`MeshRepair.cpp:1077-1146` takes closed shells and repairs the remaining
soup. A repair unit can remain open or the final set of shells can be
empty. Both lead to the no-volume diagnostic in `repair_mesh`
(`:1185-1212`). This port covers the empty set after completed shell
checks. Ares still lacks some upstream repair algorithms. An unsupported
operation cannot establish that Native would leave an open unit.

## Rust boundary

The shared entry in `project/export_stl/repair.rs` distinguishes a
completed repair, a proved empty volume and an unsupported operation.
Both successful and unsuccessful attempts must preserve source-face
provenance for the sliced caller. On failure discard appended vertices
and restore the original faces. An empty remainder beside a surviving
closed shell is a successful repair of the volume. Only the combined
shell result decides whether the volume is empty. See the
[sliced repair contract](2026-12-12-cli-repair-sliced-route-spec.md) for
continuation before slicing.

On raw `--export-stl` and `--export-stls` with `--repair`,
`project/export_stl.rs` exports the restored mesh for a proved empty
volume. Keep input order and the default stderr behavior. Unsupported geometry
continues to produce an error. Without explicit repair the existing
loader and placement rules apply. Arranged export, project export and
sliced repair have separate contracts.

For a successful repair, preserve the existing export byte rules. A
weld-only outcome with no other changes uses the original corner order
(`MeshRepair.cpp:1082,1144-1165`). Rebuilt faces retain the representative
halfedge order (`:1175-1177`). The volume and instance transforms each
round to binary32 (`Model.cpp:1675-1703`).

## Witnesses

For `duplicate-minimal.stl` all 16 holes close. The resulting 16 shells
are flat and none survives. Compare Native's exported bytes to its
unrepaired control and to Ares. In a second invocation follow this input
with `contradiction-rollback.stl`. The first object stays unchanged, the
second grows from 14 to 18 triangles, and repair adds no stderr output.
Compare against Native's control to account for hull diagnostics already
present during import. Exercise both raw switches. The separate joined-mesh
witness in `cli-repair-close-cracks.md` checks that dropping the same flat
fans alongside a solid leaves the solid alone.
