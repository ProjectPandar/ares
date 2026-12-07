# Remove isolated STL facets after matching nearby edges

Reference: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Import order and scope

`Plater::priv::load_files` (`src/slic3r/GUI/Plater.cpp:8962,9835–9842`) calls
`Model::read_from_file`, whose STL branch (`src/libslic3r/Model.cpp:353–354`)
uses `load_stl`. `src/libslic3r/Format/STL.cpp:18–40` enables repair.
`trianglemesh_repair_on_import` (`src/libslic3r/TriangleMesh.cpp:114–145`)
checks nearby edges for up to two passes, then calls
`stl_remove_unconnected_facets` if open edges remain. Normal directions,
normal values and volume follow (`:161–183`); hole filling is disabled
(`:148–159`).

On ordinary Ares STL import (`crates/ares-core/src/stl/repair.rs::into_triangles`),
keep a candidate where nearby matching closed a nonempty remainder and every
other facet has zero neighbors. The current `repaired_links` discards any
matched candidate with an open edge before `repair_neighbors` can remove its
isolated facets. Run the existing isolated-facet deletion on the candidate
before the final closed two-use edge check. Determine isolation from the
recorded links **after** nearby matching, not from the original coordinates
or the exact-only pass. Use the original minimum and tolerances for the two
nearby scans, including the facets that will be deleted.

`deps_src/admesh/connect.cpp:513–543,640–650` visits facets in slot order.
When a facet has zero neighbors, replace it with the last facet and its
neighbor record, update reciprocal links to the new index, and examine the
same slot again. Do not sort the surviving facets or compact them in stable
order. After deletion, admit the candidate only if the remainder is
nonempty, nondegenerate, and its closed two-use edge links agree with the
recorded links. Hand off the preserved facet order and repaired links to
the existing normal and volume passes. If any requirement fails, ordinary
import must not expose partially moved or removed facets.

Reuse the existing exact-only isolated-facet path and keep exact closed
inputs on their current path. Do not change standalone `--export-stls`
admission. Defer inputs that need post-weld degenerate-facet removal
(`connect.cpp:545–638`), combined repeated-corner removal, partly connected
open shells, empty remainders, and nonmanifold edges. Keep the existing
representable-cell guard in the nearby pass.

## CLI verification

Use `--arrange 0 --orient 0 --export-3mf out.3mf model.stl` on both real CLIs,
with an outward-wound 10 mm binary STL cube. Nearby variants shift zero-based
top facet 2 by +0.0005 mm Z. The detached triangle at `(60,60,15)`,
`(80,60,15)`, `(60,80,15)` cannot match a cube edge in either pass.

| Input | Expected imported mesh |
| --- | --- |
| Exact cube | Original ordered cube. |
| Shifted cube | Original ordered cube after nearby matching. |
| Exact cube + final detached triangle | Original ordered cube after zero-neighbor removal. |
| Shifted cube + final detached triangle | Original ordered cube after both stages. |
| Exact cube with final facet moved to first | Cube in the order `[11, 0, 1, …, 10]`. |
| Shifted cube with detached triangle first | Cube in the order `[11, 0, 1, …, 10]`; stable compaction would instead preserve `[0, 1, …, 11]`. |

Compare the complete raw `3D/Objects/model.stl_1.model` member with live
Native in both lanes, requiring successful exports, 8 vertices and 12
facets in the Native output, and exact bytes in the Ares output. Do not
normalize XML, compare counts alone, or check in Native artifacts. The
reordered exact control and the first-slot witness produce identical Native
members in both lanes, distinct from the original order. Before repair,
Ares should match on the exact, shifted-only, detached-only, and reordered
exact controls, and differ on the two inputs needing both stages.
