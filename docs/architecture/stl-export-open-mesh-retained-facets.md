# STL export of open and over-used meshes retained by import repair

OrcaSlicer v2.5.0 loads every STL with repair on (`Format/STL.cpp:23`,
`TriangleMesh::from_stl`, `TriangleMesh.cpp:197`). After the exact pass,
the nearby welds and unconnected-facet removal, hole filling stays compiled
out (`TriangleMesh.cpp:149-159`, "Don't fill holes ... let the slicing
algorithm close gaps in 2D slices"), and the remaining steps only fix
normal directions/values, flip on negative signed volume and re-verify
neighbors (`TriangleMesh.cpp:165-193`). No step rejects open edges or edges
used more than twice. The mesh enters the model as an
`indexed_triangle_set` (`STL.cpp:39`) whose stats always carry
`volume = its_volume(its)` (`TriangleMesh.cpp:61-64`, computed for every
mesh including open ones; `its_volume` itself at `TriangleMesh.cpp:1479`).
The unit thresholds read that volume directly
(`Model::looks_like_saved_in_meters`, `Model.cpp:1016`, threshold
`0.008`; `looks_like_imperial_units`, `Model.cpp:978`, threshold `8.0`).
Export writes the retained facets unconditionally:
`Slic3r::store_stl` returns true regardless (`Format/STL.cpp:49-50`) and
`its_write_stl_binary` writes whatever indices the set holds
(`TriangleMesh.cpp:1793`).

## Ares destination

The STL export loaders currently require a closed remainder:
`stl::load_closed` (`crates/ares-core/src/stl.rs:19`) backs the arranged
and raw mesh loaders (`project/export_stl/geometry.rs:91`), the orient
route's model loader (`project/export_stl.rs:252`) and the unit-conversion
solid volumes (`geometry.rs:51`). The import loader on the same inputs
already implements the upstream outcome: `repair::into_triangles`
(`crates/ares-core/src/stl/repair.rs:25`) returns the welded candidate for
open meshes, the authored facets when no repair links form, and `None` for
the solid volume in both cases (`stl.rs:14`).

This slice retargets the export loaders at that outcome:

- The mesh loaders take the triangles from `stl::load` instead of
  `load_closed`. Facet order, welding and the volume-sign flip are the
  import repair's, exactly as on the slice and `--export-3mf` routes.
- The orient and unit-conversion routes are the exception: they refuse
  meshes whose repair returned no solid volume (open/preserved outcomes)
  by name. Both routes consume the repaired solid volume upstream from
  mesh stats that exist for open meshes (`its_volume`,
  `TriangleMesh.cpp:1479`, thresholds at `Model.cpp:978,1016`), but Ares
  only computes that volume inside closed-shell repair, and the two
  consumers do not survive open shells today: orientation scoring over
  open shells is not ported (measured on these inputs it rejects a
  near-planar hull as not three-dimensional and picks a different stable
  face than upstream on the open cube), and feeding a computed near-zero
  volume into unit conversion scaled the near-planar input into the
  arrangement comparator overflow. Closed remainders keep their admitted
  orient and convert routes unchanged; no orient or convert witness is
  claimed for retained-open inputs.

## Included and deferred

Included: the six census inputs whose repaired meshes stay open or
over-used — `cube10-open`, `cube10-degenerate` (repeated-corner facet
removed, open remainder), `overhang`, `sparse-runtime`, `bridge` (edges
used four times, no open edge) and `duplicate-minimal` — on the
`--export-stl` and `--export-stls` routes, singular and plural, plain
(default arrangement) and `--arrange 0`, plus the arranged-path
`--repair` flag (unread there, as today). `bridge` pairs its over-used
edges under the exact-hash alignment, so its repair returns a solid
volume and it is admitted on every route including orient and convert.

Deferred by name: the orient routes (`--orient 1`, arranged or raw) and
`--convert-unit` refuse retained-open meshes as above until their open
shell consumers are ported; the raw (non-arranged) `--repair` route keeps
its exact cleanup domain (`project/export_stl/repair.rs`); open meshes
there stay refused with it. Malformed STL parsing and every other refusal
outside the import loader's outcomes are unchanged.
