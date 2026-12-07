# Painted blockers with non-Organic tree support on belts

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) maps `default`, `tree_slim`, `tree_strong`, and `tree_hybrid` to distinct support styles, and `tree(auto)` to `stTreeAuto` (`src/libslic3r/PrintConfig.cpp:459–466,482`). Those four styles use `TreeSupport::detect_overhangs` (`src/libslic3r/Support/TreeSupport.cpp:1901–1916`). It adds projected painted blockers to the per-layer blocker polygons (`:1174–1178`), then unions and expands them and subtracts them from overhangs, cantilevers, and sharp-tail overhangs (`:1254–1260`). The projection composes the sliced object's transform with the volume transform (`src/libslic3r/PrintObject.cpp:5494–5510`). Shared blocker handling does not make the styles' branch geometry interchangeable.

## Ares boundary

`crates/ares-core/src/project_slice/belt.rs:163–171` delegates painted support admission to `belt/painted_support.rs`. Its Automatic tree arm admits build-plate-only Default and Slim (`:33–39`); its state check requires blockers with no enforcers or other facet states (`:51–62`). Add Strong and Hybrid to that explicit style list. Reuse the existing blocker projection and support generation without changing geometry or the other support modes.

Keep all existing bounds: enabled Automatic support, blocker-only facet paint, build-plate-only routing, by-layer slicing, one printable model volume and placement, one configured and used filament, X-axis 45° slice rotation, and no brim, raft, enforced support layers, or separate annotation volumes. Model landings, enforcer and mixed paint, and other rotations or placements remain out of scope. Organic remains excluded because it dispatches to `generate_tree_support_3D` instead of this detector (`TreeSupport.cpp:1905–1907`).

## Parity checks

Use one synthetic overhang with two painted underside blocker facets. Run **painted Strong** and **painted Hybrid** as independent witnesses: OrcaSlicer emits base and interface extrusion for both, while Ares rejects them before slicing. Each painted witness must retain extrusion and reduce positive moves in both support roles relative to its corresponding **unpainted Strong** or **unpainted Hybrid** control. Keep **painted Default** and **painted Slim** with the same blocker facets as controls for existing admission. Require complete ordered saved-project CLI G-code parity with Native in both reference modes, using only the existing generator and vendor timestamp normalization.
