# Complete STL import repair

## Source boundary

This slice finishes the source-cited rewrite of OrcaSlicer's STL import
repair sequence. References are to v2.5.0,
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

| Upstream source | Included behavior | Rust destination |
| --- | --- | --- |
| `src/libslic3r/TriangleMesh.cpp:95-195` `trianglemesh_repair_on_import` | Exact links, two nearby passes, unconnected/degenerate removal, direction and normal-value passes, volume sign reversal, neighbor verification, and the final exact refresh when repeated-corner facets were removed. Empty initial meshes return before repair. | `crates/ares-core/src/stl/repair.rs` sequence over one `State` |
| `deps_src/admesh/connect.cpp:508-650` `stl_remove_unconnected_facets` | Collapse of degenerate facets created by nearby welding, neighbor rewiring and counter updates, then removal of zero-neighbor facets by swap-removal. | `crates/ares-core/src/stl/repair/remove.rs` |
| `deps_src/admesh/connect.cpp:54-113,177-239,432-506` | Exact edge hashing and `load_exact` shortest-edge update, nearby grid cells, FIFO edge matching per key, different-facet requirement, reciprocal neighbor links and connected-facet counters. | `crates/ares-core/src/stl/repair/connectivity.rs`, `nearby.rs` |
| `deps_src/admesh/connect.cpp:227-331,340-425` `match_neighbors_nearby`, `change_vertices` | Both endpoint write choices computed before mutation; fan walk around the moved vertex; return when the walk reaches its seed; cycle beyond the fan bound is a typed error. | `crates/ares-core/src/stl/repair/nearby.rs` |
| `deps_src/admesh/stlinit.cpp:310-313,349-367,397-398` | Tolerance starts at the read-time first-edge `shortest_edge`, then exact matching lowers it over retained facets; increment is read-time bounding diameter divided by 10000; bounds include facets removed later. | `ReadStats` in `stl/repair.rs`, updated by exact matching |
| `deps_src/admesh/normals.cpp:35-240`; `util.cpp:248-297` | Direction propagation, rollback, normal values and signed volume/reversal on the surviving facets. | Existing `stl/repair/normals.rs`, `volume.rs`, now run on every nonempty repaired mesh |
| `deps_src/admesh/shared.cpp:35-108` `stl_generate_shared_vertices` | Shared vertex extraction using the final repair links, not recomputed links. | `stl/repair/shared_vertices.rs::index_linked` |
| `src/libslic3r/TriangleMesh.cpp:197-235,1479-1495` | `from_stl` builds the indexed mesh and `fill_initial_stats.volume = its_volume(its)`, used by `--convert-unit` (`TriangleMesh.cpp:224`; `Model.cpp:978,1016`). | `stl.rs::LoadedStl` carries shared vertices, indices and `its_volume`; `project/export_stl/geometry.rs`, `project/domain/multipart.rs`, `project/domain/stl_units.rs`, `project/export/geometry/load.rs` |

The previous Ares scaffold treated closed and open repairs as alternative
topologies and discarded nearby work unless the result became exactly closed;
that fallback layer and the recomputed fan links are replaced by the one
sequence above. `mesh_from_model` and its callers consume the shared indexed
mesh produced by import instead of welding triangles by coordinates.

## Repair sequence

For a nonempty read facet list:

1. Exact pass removes repeated-corner facets by swap-removal while rechecking
   the replacement slot, resets links and connected-facet counters, and links
   equal edges with FIFO different-facet matching. The shortest edge is lowered
   over every edge of the surviving facets; read-time bounds and first-edge
   shortest edge remain the source values.
2. If not all facets have three links, run two nearby passes with tolerance
   `shortest_edge` and then `shortest_edge + bounding_diameter / 10000`.
   Each pass rebuilds its edge table from currently open edges of facets in
   index order and edge order 0, 1, 2. A match records links and moves vertices
   by the upstream fan rule. A fan walk that cycles without reaching its seed
   returns `SliceError::StlRepairCycle` instead of hanging.
3. If still not all facets have three links, remove degenerate facets created
   by welding (collapsing the repeated edge, rewiring both neighbors, updating
   counters and swap-removing), then remove facets with zero neighbors by
   swap-removal while updating moved reciprocal pointers.
4. Run normal directions, normal values and signed volume in source order; a
   strictly negative volume reverses every surviving facet and recalculates
   its normal.
5. If repeated-corner facets were removed and facets remain, run the exact pass
   again to refresh links, then generate shared vertices from those links and
   compute `its_volume`.

No branch keeps the unrepaired mesh. A mesh that becomes empty after facet
removal is rejected at load; a repeated-corner-only mesh reports the existing
degenerate-facet error.

## Determinism and portability

Matching uses insertion-ordered per-key waiting lists; hash iteration order is
not observable. Grid cells outside int32 and NaN map to one defined value
through an explicit function; see
[ARD-0119](ard-0119-stl-grid-cell-cast.md). No unsafe code or native
dependencies are added.

## Included and deferred

Included: exact and nearby repair, degenerate collapse during unconnected
removal, open retained results, repeated-corner final refresh, shared-vertex
links and `its_volume` for unit conversion (diagnosis rows 1-6 and 10).

Deferred: non-finite vertex admission and NaN-facet replacement (row 7, chain
2), ASCII parser grammar and line count (rows 8-9, chain 3), hole filling
(`#if 0` in `TriangleMesh.cpp:148-159`), and `--repair` volume algorithms owned
by `project/export_stl/repair/`.

## Regression inventory

Public CLI tests compare complete binary STL bytes with Native for generated
meshes of rows 1, 2, 3, 4, 5, 6 and 10, and compare complete sliced G-code for
an open welded shell and a cracked shell, plus a closed mesh and an equal
control. The frozen 11 witnesses, all 247 distinct real STL files, and 400
random meshes are checked against Native/stored exports and the upstream
harness before review.
