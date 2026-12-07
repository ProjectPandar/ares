# Painted blockers with Tree Slim support on belts

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) maps `tree_slim` to `smsTreeSlim` and `tree(auto)` to `stTreeAuto` (`src/libslic3r/PrintConfig.cpp:464,482`). Default and Slim both call the non-Organic overhang detector (`src/libslic3r/Support/TreeSupport.cpp:1901–1916`). The detector adds projected blocker facets to the per-layer blocker polygons (`:1174–1178`), using the sliced object's transform composed with the volume transform (`src/libslic3r/PrintObject.cpp:5494–5510`). The same code unions and expands those polygons, then subtracts them from overhangs, cantilevers, and sharp-tail overhangs (`TreeSupport.cpp:1254–1260`). Slim and Default share this blocker path, not necessarily the resulting support geometry.

## Ares boundary

`crates/ares-core/src/project_slice/belt.rs:163–171` delegates painted facets to `belt/painted_support.rs`. Its tree style arm admits only build-plate-only Automatic Default (`:33–35`); the paint-state check already requires blockers with no enforcers or other facet states (`:49–60`). Admit `TreeSlim` through that same arm, without changing facet projection or support generation.

Keep enabled Automatic tree support, build-plate-only routing, one printable model volume and placement, one configured and used filament, by-layer slicing, and X-axis 45° slice rotation. Keep rejecting model landings, alternative placements or rotations, enforcers or mixed paint, brim, raft, enforced support layers, and separate annotation volumes in this slice. Preserve unpainted Slim and painted Default behavior. Hybrid and Strong share the non-Organic detector, but their painted output has not been verified here; defer them. Organic uses `generate_tree_support_3D` instead (`TreeSupport.cpp:1905–1907`) and also remains out of scope.

## Parity checks

Use the same synthetic overhang for three saved-project CLI cases: **Tree Slim with two painted underside blocker facets** (witness), **Tree Slim without paint**, and **Default tree with the same blockers**. The witness currently rejects support in Ares; in OrcaSlicer it retains base and interface extrusion while reducing positive extrusion moves in both roles versus unpainted Slim. Require each case to produce G-code that matches the complete ordered Native output in both reference modes, using only the existing generator and vendor timestamp normalization.
