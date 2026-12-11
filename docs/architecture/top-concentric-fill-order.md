# Top-surface Concentric fill loop order

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) projects the
surface fill order in `src/libslic3r/Fill/Fill.cpp:1010-1014`: for a
Concentric top surface, `params.fill_order` takes
`region_config.top_surface_fill_order.value`. For full-density Concentric
fill, the thick-polyline route in
`src/libslic3r/Fill/FillConcentric.cpp:146-194` collects every Arachne
extrusion line, rotates each closed loop to the point nearest the previous
end (seeded at `Point(0, 0)`), clips ends with `loop_clipping`, drops
invalid paths, and — for the default order only — finishes with
`reorder_by_shortest_traverse(thick_polylines_out)`. Forced inward/outward
orders instead stable-sort by `inset_idx` and keep that sequence
(`FillConcentric.cpp:156-165`). `src/libslic3r/ShortestPath.hpp:41-55`
implements the reorder by chaining the paths' front points with
`chain_points(start_point)` and no start point
(`ShortestPath.hpp:19`; `ShortestPath.cpp:1565-1574`).

Bind the current region's order for Concentric in
`crates/ares-core/src/project_slice/group_fills/params/projection.rs`
(lines 97-108). `fill_entities/concentric.rs::append_configured` carries
that order through `concentric/generate.rs` and
`concentric/finalize.rs`; `finalize_standard_polylines` rotates closed
loops to the junction nearest the previous end, clips, filters, and
applies `reorder_thick_polylines`
(`perimeters/classic/shortest_path/entity_chain.rs:297`, chaining front
points via `chain.rs:116`) for the default order. The scope is the
full-density Concentric top-surface route.

Use the tracked Arachne wall-generator project
(`tests/parity/wall-generator-arachne/x1c-wall-generator-arachne.3mf`) with
exactly one saved GUI value changed: `top_surface_pattern` set to
`concentric` (Strength page, `src/slic3r/GUI/Tab.cpp:3167`; the fill-order
option sits beside it at `Tab.cpp:3168` and keeps its saved default).
The unchanged tracked project is the control. Compare the complete
G-code of the public slice API and CLI against Native. On the witness
surface the two engines emit the same loops and the same total
extrusion in a different order, so the confirming cases are the tracked
control and the whole-file comparison of the changed project.

Included: the default-order top-surface Concentric route on this
project, with the bottom-surface Concentric fill-order behavior as an
unchanged regression control.

Deferred: forced inward/outward top-surface orders (included only if
the diagnosis proves the same first diverging operation), internal-solid
Concentric, sparse Concentric, and spiral-inset/archimedean/octagram
center-based patterns.
