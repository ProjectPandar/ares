# Remove repeated-corner facets when the remainder is open

Reference: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Import order

`src/libslic3r/Format/STL.cpp:18-40` loads with repair enabled.
`trianglemesh_repair_on_import` (`src/libslic3r/TriangleMesh.cpp:95-108`) calls
`stl_check_facets_exact` before any edge matching. In
`deps_src/admesh/connect.cpp:441-454`, a facet whose two corners are exactly
equal is replaced by the last facet, the list shrinks, and the same slot is
rechecked. The facet is gone from the imported mesh regardless of what the
remainder looks like; nearby passes, unconnected-facet removal, normal
repair and volume follow (`TriangleMesh.cpp:114-183`), and the exact pass
runs again at `:191-192` when degenerates were removed. Hole filling stays
disabled (`:148-159`).

## Rust boundary and scope

Port the removal into ordinary STL import in
`crates/ares-core/src/stl/repair.rs::into_triangles`. The closed-remainder
branch already exists (`docs/architecture/stl-exact-repeated-corners.md`):
removal with swap-with-last order, then exact edge matching. Extend it to
an *open* remainder: after removal, run the existing
`connectivity::repair_neighbors` on the surviving facets (nearby matching,
isolated-facet removal, and the open normal/volume orientation used for
inputs that never had a repeated corner) and consume its `Closed` or
`Open` result with the surviving facet order untouched.

Upstream never puts a removed facet back, so this path has no restore
fallback: an empty remainder, a remainder `repair_neighbors` cannot admit,
or an open candidate whose signed volume is unordered fails the load with
`SliceError::InvalidInput` naming the repeated-corner removal. Making
`into_triangles` return `Result` and propagating it from `stl::load` is
the whole API change; closed-remainder successes keep today's behavior
(volume `Some`, same facet order and repairs).

Inputs that never had a repeated-corner facet keep their current behavior
exactly, including the untouched-mesh fallback. In particular a collinear
facet with three distinct corners is not a repeated-corner facet:
`excluded-degenerate.stl` facet 4 stays preserved and
`excluded_domains_preserve_all_original_facets` stays green. Standalone
closed STL export admission (`into_closed_triangles`) is unchanged, and
the `--info` producer keeps refusing any degenerate facet that reaches it
from outside this import path (`project/domain/print_info.rs`).

## Restore-reliant landed tests

- `cli_info_refuses_degenerate_cube`
  (`crates/ares-cli/tests/orca_parity/cli_info.rs`): expects exit 254 and a
  degenerate-facet error. Upstream expectation (measured on both Native
  lanes): exit 0, `number_of_facets = 11`, `manifold = no`,
  `open_edges = 3`, `volume = 833.333374`. This test becomes a live-Native
  match test; slicing the same input must also match Native G-code.
- `removes_repeated_corner_at_tail`, `moves_last_facet_into_deleted_slot`,
  `rechecks_repeated_corner_moved_from_tail`
  (`export_3mf_stl/repeated_corners.rs`): remainders are closed, so they
  already pass through the closed branch and never used the restore. They
  must stay green unchanged.
- `excluded_domains_preserve_all_original_facets`
  (`crates/ares-cli/tests/stl_import_repair.rs`): no repeated-corner facet
  in either fixture; outside this path and unchanged.

## Deferred

Facets made degenerate by nearby welding and their removal
(`connect.cpp:545-638`), the second exact refresh (`TriangleMesh.cpp:191-192`),
inputs mixing repeated-corner removal with a collinear or otherwise
unadmittable remainder beyond the loud failure above, and hole filling.

## Verification

On top of this spec: `cube10-degenerate.stl` matches live Native for
`--info` (stdout/stderr/exit/`result.json`) and for sliced G-code in both
Native lanes, with `cube10.stl` and `cube10-open.stl` as controls. Public
`load_model` rejects an all-repeated-corner cube and a
repeated-corner-plus-collinear input with an error naming the removal.
The repeated-corner export cases and the excluded-domain preservation
cases above stay green in both lanes.
