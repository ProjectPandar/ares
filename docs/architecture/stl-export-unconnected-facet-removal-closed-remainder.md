# STL export after unconnected-facet removal leaves a closed remainder

OrcaSlicer v2.5.0 loads every STL through `Slic3r::load_stl`
(`libslic3r/Format/STL.cpp:18`) with import repair always on
(`TriangleMesh.cpp:95`, `trianglemesh_repair_on_import`). In
`stl_check_facets_exact` (`deps_src/admesh/connect.cpp:432`) every facet is
hashed by its exact edges (`HashEdge::load_exact`, `connect.cpp:54`); there
is no zero-area exclusion, so a collinear facet with distinct corners enters
the table like any other facet. `HashTableEdges::insert_edge`
(`connect.cpp:177`) pairs an edge only with an edge of a different facet
(`edges_equal`, `connect.cpp:237`) and deletes the matched edge from the
table (`connect.cpp:192,218`), so a third use of an edge inserts fresh
instead of failing. After the nearby weld passes
(`TriangleMesh.cpp:116-128`), `stl_remove_unconnected_facets`
(`TriangleMesh.cpp:144`; `connect.cpp:508`) removes facets left with no
neighbors (`connect.cpp:641-650`) — swap-with-last, recheck the slot. Hole
filling stays compiled out (`TriangleMesh.cpp:149-159`). What remains is
written unconditionally by `Slic3r::store_stl` (`STL.cpp:43-57`).

## Ares destination

`connectivity::classify_exact`
(`crates/ares-core/src/stl/repair/connectivity.rs:108`) currently returns
`None` for the whole mesh when it meets a zero-area facet (`degenerate()`,
`connectivity.rs:118,215`) or a third use of an edge (the occupied slot was
already `take()`n, `connectivity.rs:125`), and the closed-export mode
returns `None` whenever the exact links are not already closed
(`connectivity.rs:52`, `RepairMode::ClosedExport`).

This slice aligns `classify_exact` with `connect.cpp:177-246`: no zero-area
early return, and a waiting-edge queue per key (`edges_equal` first-match
across facets) so a matched edge leaves the table and later uses pair
separately. It then admits the closed remainder after unconnected removal in
the closed-export mode, reusing the import mode's `remove_isolated`
(`connectivity.rs:73`, the `connect.cpp:641-650` swap-remove) and requiring
every surviving facet to be closed afterwards. The import loader
(`stl::load`, `crates/ares-core/src/stl.rs:14`) takes the same aligned
classification through `repair_neighbors`, so import and export agree on
these meshes.

## Included and deferred

Included: STL inputs whose repaired facet set is a closed two-use shell
after removing facets with no neighbors — `excluded-open` (one isolated
facet), `excluded-degenerate` (one isolated collinear facet with distinct
corners) and `excluded-high-valence` (the isolated facet in triplicate; two
copies pair, the third is unconnected) under
`tests/parity/stl-closed-import-repair/`, on the `--export-stl` and
`--export-stls` routes (plain and `--arrange 0`), and on the import route
(`load_model` facet parity). The previously closed repeated-corner-removal
slice is unchanged.

Deferred: open or over-used remainders stay refused on the export routes
(hole filling is compiled out at `TriangleMesh.cpp:149`, and accepting open
outcomes needs the import loader's open topology with no solid volume);
facets that become degenerate only through the nearby weld keep the
existing closed-domain handling. The fan-link classification used elsewhere
(`fan_neighbors`) is untouched.
