# Outer brim around belt copies with Grid support

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) finishes support generation before generating brim per print object (`src/libslic3r/Print.cpp:3519–3537`). `BeltBrim.cpp:403–435` unions model-slice obstacles from all objects, translated into the brim owner's frame, and adds only that owner's support-fill coverage. A matching support layer is the first whose `print_z >= band_z - tolerance`, accepted if `print_z <= band_z + tolerance` (`PrintObject.cpp:1331–1336`). Both the coincident band and the apron use half the band's height as tolerance (`BeltBrim.cpp:561–595`). Support lookup is independent of whether the owner also has a model slice at that height. Foreign support does not clip another object's brim.

`BeltBrim.cpp:425–429` requests the installed support layer's `support_fills.polygons_covered_by_spacing()` with default zero epsilon (`ExtrusionEntityCollection.hpp:139–143`). The collection delegates to each path (`ExtrusionEntityCollection.cpp:110–114`); the offset is half the scaled flow spacing, not half the extrusion width (`ExtrusionEntity.cpp:86–94,118–122,366–370`). This uses the path's width, height and bridge role; it does not use merged support islands or support-slice polygons.

## Existing Grid path in Rust

Paths below are relative to `crates/ares-core/src/project_slice/` on `9ffacd316`. Ares runs the ordinary **non-tree Grid support** path, corresponding to Native `PrintObject::_generate_support_material` calling `PrintObjectSupportMaterial::generate` (`PrintObject.cpp:5088–5128`). `support_material/project.rs:319–386` calls `generate_grid_support_geometry` with the object-local belt floor and local layers, then `generate_grid_support_toolpaths`, and restores installed support layers to global print Z. `support_material/project/frame.rs:23–60` handles the Z shift and local floor. `support_material/install_layers.rs:11–25` already exposes the installed `print_z` and final `support_fills`. The Grid generator and its existing first-layer support treatment are not replaced or bypassed.

The **support-only control already matches complete ordered Native G-code in both official and seeded lanes** on this base. So does the brim-only control, using only the existing generator/vendor-time normalization. The combined fixture reaches `belt_printer: support` before geometry; Native slices it and emits real support and clipped brim.

## Rust destination and scope

| Seam | Change |
| --- | --- |
| Support-layer obstacle | `gcode_emit/layers/schedule.rs:135–154` already holds the installed support by owner. Pass it into `belt/brim/mod.rs:43–51` and use the current owner's slice of the array in `belt/brim/bands.rs::Context::obstacles` (`:113–144`). Match the installed layer in global print Z with the band tolerance and add its local spacing polygons independently of model-layer lookup. Union with the existing model-slice obstacles before `bands.rs::Context::band` subtracts them. Preserve existing model intersection and owner shifts. |
| Spacing coverage | Move the existing path offset primitive (`gcode_emit/footprint/coverage.rs:4–16`), flow-spacing math (`gcode_emit/footprint/islands.rs:234–240`) and support-fill walk (`islands.rs:290–330`) into shared `extrusion_coverage.rs`. Supply zero scaled epsilon for belt; keep the existing flat-bed `support_no_brim` caller's epsilon and its separate tree-island behavior (`islands.rs:261–287`). Offsets remain square-ended path coverage in slice coordinates; no change to emitted support paths. |
| Admission | `belt.rs:129–152,211–245` and `belt/brim/mod.rs:68–98` both guard this combination. Add only the witnessed by-layer exception: two placements of the same single-part source, one configured and used slot, regular tilted X45, positive-width outer-only brim and ordinary automatic Grid support, no enforced or painted support, raft or purge. Keep raft validation, support-only, brim-only and all other admissions unchanged. |

Do not change tool ordering, support generation, other brim styles, or foreign support obstacles. If adding the owner-local coverage leaves a separate motion or ordering discrepancy, report the first difference before broadening this slice.

## Verification

Use the three saved-project variants of the same two-copy overhang: Grid support with 4 mm outer brim, support-only, and brim-only. Require Native positive-E support/interface and brim extrusion where enabled, and an actual changed brim endpoint at the owner-local support contact compared with brim-only (for example X53.0 to X52.18 on the matched band in the measured witness). Do not assert raw move counts. Before the fix, only the combined case must fail in Ares for the support admission reason. After the fix, compare complete ordered Native and Ares G-code in official and seeded lanes with pinned resources and fresh enum directories. Compare both controls' raw Ares bytes against the unchanged base and require no belt broad pass-to-fail regressions.
