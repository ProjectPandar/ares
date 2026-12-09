# Painted blockers with Automatic tree support on belts

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) resolves tree `default` to Organic (`src/libslic3r/Support/SupportParameters.hpp:215–218`). Default and explicit `organic` therefore dispatch to `generate_tree_support_3D`. Slim, Strong, and Hybrid call `detect_overhangs` directly (`src/libslic3r/Support/TreeSupport.cpp:1901–1916`). The Organic generator also calls `detect_overhangs` and consumes its per-layer overhangs (`src/libslic3r/Support/TreeSupport3D.cpp:3527–3541`).

The shared detector projects painted blockers into the sliced object's frame, expands their union, and subtracts it from overhangs, cantilevers, and sharp-tail overhangs (`TreeSupport.cpp:1174–1178,1254–1260`; `src/libslic3r/PrintObject.cpp:5494–5510`).

## Ares boundary

`crates/ares-core/src/project_slice/belt.rs:163–171` delegates painted support admission to `belt/painted_support.rs`. Its `TreeAuto` arm checks the configured style and admits Default, Slim, Strong, and Hybrid (`:33–42`). Add explicit Organic to this list. `support_material/style.rs:14–17` already routes Default and explicit Organic to the same generator, so neither blocker projection nor support geometry needs to change.

Keep enabled Automatic support, blocker-only facet paint, build-plate-only routing, by-layer slicing, one printable model volume and placement, one configured and used filament, X-axis 45° slice rotation, and no brim, raft, enforced support layers, or separate annotation volumes. Model landings, enforcer and mixed paint, and other rotations or placements remain out of scope.

## Parity checks

Use one synthetic overhang. The witness is **explicit Organic with two painted underside blocker facets**. The controls are **unpainted explicit Organic** and **Default with the same painted blockers**. The witness must retain support extrusion and reduce positive Support moves relative to unpainted Organic. Native's two painted outputs differ only in the serialized `support_style` line. Keep that line in the comparison so the test verifies the saved configuration as well as the toolpaths.

Retain the existing Strong, Hybrid, Slim, and Default parity cases. Require complete ordered saved-project CLI G-code parity with Native in both reference modes, using only the existing generator and vendor timestamp normalization.
