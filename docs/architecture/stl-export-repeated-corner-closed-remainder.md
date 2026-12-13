# STL export of repeated-corner facets with a closed remainder

OrcaSlicer v2.5.0 loads every STL through `Slic3r::load_stl`
(`libslic3r/Format/STL.cpp:18`), which calls
`TriangleMesh::ReadSTLFile(path, true, ...)` (`STL.cpp:23`) and adds the result
as one `ModelObject`/`ModelVolume` (`Model.cpp:631`). The import repair
`trianglemesh_repair_on_import` (`libslic3r/TriangleMesh.cpp:95`) starts with
`stl_check_facets_exact` (`TriangleMesh.cpp:108`), whose first pass removes
every facet with a repeated corner — swap-with-last, recheck the same slot —
before any neighbor hashing (`deps_src/admesh/connect.cpp:441-456`). The
remaining facets then go through exact neighbor pairing, normal-direction
fixing, normal recalculation and the signed-volume flip
(`TriangleMesh.cpp:165-180`), and the export write
`Slic3r::store_stl(path, model_object, true)` (`STL.cpp:53`,
`OrcaSlicer.cpp:8358`) writes the retained facets unconditionally
(`STL.cpp:43-51`); no step admits only closed meshes.

## Ares destination

`stl::load_closed` (`crates/ares-core/src/stl.rs:19`) backs every STL export
loader: the arranged route (`project/export_stl/geometry.rs:91`), the raw
orient route (`project/export_stl.rs:252`) and the unit-conversion solid
volumes (`geometry.rs:51`). It currently calls
`repair::into_closed_triangles` (`crates/ares-core/src/stl/repair.rs:87`),
which refuses any mesh whose repaired topology is not closed.

The import loader already implements the upstream order on this shape:
`repair::into_triangles` removes repeated-corner facets first
(`repair.rs:68`), then takes the exact closed path when the remainder pairs
(`repair.rs:29-37`), and finishes with the same normal/volume fixing
(`repair.rs:93`). This slice gives `into_closed_triangles` that same first
step, mirroring `connect.cpp:441-456`: remove repeated-corner facets, then
require the closed remainder via the existing `closed_neighbors`
(`crates/ares-core/src/stl/repair/connectivity.rs:20`). The closed-remainder
requirement, the returned solid volume and the refusal for every other shape
are unchanged.

## Included and deferred

Included: STL inputs whose facets change only by repeated-corner removal and
whose remainder is a closed two-use shell — `repeat-tail`, `repeat-middle`
and `repeat-chain` under `tests/parity/stl-exact-repeated-corners/`, on the
`--export-stl` and `--export-stls` routes, plain (default arrangement) and
with `--arrange 0`. The already-closed `clean` and `clean-last-swapped`
inputs are regression controls.

Deferred: open or over-used remainders (hole filling is compiled out upstream
at `TriangleMesh.cpp:149`, and acceptance there needs the open outcomes of
the import loader), and facets removed as unconnected after exact pairing.
Both stay refused by `load_closed` until their own slices.
