# Spec — raw STL export routes run the sliced repair entry on `--repair`

## Gap

The raw STL export routes (`--export-stl`, `--export-stls` without
arrangement) call the exact-only cleanup directly
(`project/export_stl.rs` raw loop: `repair::exact_cleanup`), so `--repair`
there refuses every mesh the exact branch refuses — including meshes the
sliced repair route already handles (winding reorientation, planar and
quadrilateral hole fills, closed non-manifold fan splitting). Upstream runs
one repair for every route: `volume->repair(true)` per volume
(`OrcaSlicer.cpp:5246-5258`, `Model.cpp:3029-3048`), exports the repaired
mesh when modified, the original mesh when unmodified, and continues with
the original mesh (warning only) when repair fails.

## Included behavior

On the raw STL routes with `--repair`, the ported repair is the same entry
the sliced route uses (`exact_cleanup_indexed_sliced`,
`project/domain/repair.rs`): exact cleanup, then winding orientation
(including fan splitting with a grown vertex array), then the planar hole
fill, in that order, and nothing else. Success exports the resulting mesh
(faces and possibly vertices replaced exactly as the sliced route replaces
them); the unmodified case exports the original faces untouched
(`MeshRepair.cpp:1082`, `:1144`, `:1165`, `:1210` — see
`cli-repair-winding-orient.md`). Every refusal of that entry propagates as
the named refusal today — there is no continue-on-failure path in this
slice. Without `--repair`, and on the arranged and export-3MF routes,
behavior is unchanged (the shared `exact_cleanup` is untouched).

Measured coverage on the 14-input corpus (premise): the sliced entry
already succeeds on 10 inputs (9 upstream-modified — planar fills and
multi-shell reversals — plus the unmodified bridge), and refuses 4 by name.
Byte equality of the exported repaired STL against Native is the witness
contract for the 10; the 4 keep refusing. Two byte rules from the export
path itself apply on top of the sliced entry's faces: a weld-only outcome
(every repaired facet a cyclic rotation of the cleaned facet, same order)
exports the unrotated cleaned faces, because an unmodified volume writes
no rebuilt mesh (`MeshRepair.cpp:1082`, `:1165`, `:1210`); and a lone patch
face exports through its border halfedge (`Euler::fill_hole` sets the face
halfedge to `h`, `CGAL/boost/graph/Euler_operations.h:1186-1198`), one
cyclic step before the closing-halfedge rotation the sliced entry applied.

## Deferred

- Continue-with-unchanged-mesh on upstream repair failure
  (`OrcaSlicer.cpp:5254-5255`): only once `stitch_borders`/`snap_borders`/
  `fill_holes` are ported (`MeshRepair.cpp:634-643`, `:1060-1065`) so the
  ported repair itself returns the closed=false outcome
  (`MeshRepair.cpp:1106-1108`). Until then `duplicate-minimal` stays refused
  by name; deciding from mesh shape that upstream would fail is not a port.
- Boundary and winding repairs include `excluded-high-valence` and
  `sparse-runtime`. For `contradiction-rollback`, orientation creates
  a boundary in a previously closed unit. The repaired faces follow
  the loop order in `cli-repair-orient-open-merge-boundary.md`.
- Loader-scope gates are not part of this slice; the base carries the SG
  loaders (merged `9930075522`), and the branch rebases onto the W8
  integration tip when it has both stacks.

## Witnesses

Parity tests `cli_repair_stl_route_*` (child module
`export_stl/repair_route.rs`) run `--arrange 0 --repair --export-stl` and
`--export-stls` on the 14 recensus inputs and compare exit, streams,
inventory and exported STL bytes against Native in both lanes: the 10
covered inputs byte-equal, the 4 remaining inputs refused by name on the
Ares side. Each covered witness fails at the base commit with the
exact-cleanup closed-shell refusal.
