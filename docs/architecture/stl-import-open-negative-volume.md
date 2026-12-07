# Reverse open STL shells with negative signed volume

Reference: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Import boundary

`Plater::priv::load_files` (`src/slic3r/GUI/Plater.cpp:8962,9835–9842`)
reaches `load_stl` through `Model::read_from_file`
(`src/libslic3r/Model.cpp:353–354`). `src/libslic3r/Format/STL.cpp:18–40`
enables repair. `trianglemesh_repair_on_import`
(`src/libslic3r/TriangleMesh.cpp:161–183`) runs normal direction repair,
recomputes normal values, then calculates volume even if edges remain open.

`deps_src/admesh/util.cpp:248–297` accumulates signed volume in facet order
around the first facet's first corner. `stl_calculate_volume` reverses all
facets only when this value is strictly negative.
`deps_src/admesh/normals.cpp:35–65,230–240` swaps corners 0 and 1 in each
facet, skips missing neighbors when updating reciprocal slots, and
recomputes the reversed facet's normal. It does not reorder facets or
close an opening.

## Rust scope

In `crates/ares-core/src/stl/repair.rs::into_triangles`, reuse the existing
closed path's global reversal for an admitted open candidate whose volume
after direction and normal-value repair is `< 0.0`. Today that candidate
is discarded and its input geometry retained. Keep the existing ordered
volume arithmetic and strict comparison; do not use an epsilon or reverse
components independently. Preserve the unchanged path for nonnegative
volumes and the existing fallback for unordered (NaN) sums. A repaired
open shell still reports no solid volume: the signed sum is an orientation
heuristic on that geometry, not a solid-volume measurement.

Do not expand open topology admission: candidates still require exact one-
or two-use edges, no nearby matches and no facet deletion. Closed repair,
standalone STL export admission, indexing, writer order, placement and
hole-filling policy are unchanged.

## CLI verification

Use an outward 10 mm binary STL cube and its open counterpart with
zero-based facet 11 omitted. Make inward variants by swapping corners 0
and 1 of every facet and negating each authored normal. Their shared
edges and authored normals agree with the inward winding, so the local
normal-direction pass does not reverse them. In the open inward witness,
the first corner is `(10,10,0)` and the signed float sum is about
−833.333374 mm³. Both Native lanes reverse all 11 facets in place, leaving
the opening. The closed outward, closed inward and open outward cases
already match; only the open inward case differs without this change.

Run real top-level `--arrange 0 --orient 0 --export-3mf out.3mf model.stl`
in both Native lanes and in Ares. Require successful export, compare all
bytes of `3D/Objects/model.stl_1.model` against live Native, and check that
Native emits eight vertices and 12 closed or 11 open facets. Do not
normalize, rotate, sort, or compare counts alone.
