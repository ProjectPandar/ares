# Observe installed support material

## Source boundary

References use OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

- `src/libslic3r/Print.cpp:3512–3543`, `Print::process`, snapshots the per-object completion state, joins support generation, runs the belt-brim pass, and then dispatches `posSupportMaterial` serially for print objects that completed the step in this pass.
- `src/libslic3r/PrintObject.cpp:962–1015`, `PrintObject::generate_support_material`, completes the step even if the settings and layer schedule leave the support-layer list empty.
- `src/libslic3r/Layer.hpp:302–322`, `SupportLayer`, owns `support_islands` and `support_fills`. `src/libslic3r/Support/SupportCommon.cpp:1467,1549` defines `generate_support_layers` and `generate_support_toolpaths`. The upstream plugin host exposes support layers as base `Layer` views through `PrintObject.support_layers` in `src/slic3r/plugin/host/PluginHostSlicing.cpp:318–325`.

The [P1 core seam](plugin-p1-core-seam.md#hook-placement-and-payloads) defines a read-only view of installed layers, footprints, and paths. The [hook catalog](../plugin-system.md#slicing-steps) places support after contouring. [ARD-0112](ard-0112-plugin-host.md#decisions) decisions 1, 4, and 6 govern the core contract, deterministic callback order, and inactive byte identity.

## Rust hook contract

Add a typed `HookInput::SupportMaterial` view in `crates/ares-core/src/plugin.rs`. It borrows one print object's installed support layers for the duration of the callback. Each layer exposes its existing ID, print Z, height, support slices, support islands, and extrusion paths. Expose the stored role, width, bead height, volume per length, and object-local integer path samples with the coordinate scale in millimeters per unit. Keep layer order and the stored collection traversal order. Final extrusion scheduling still takes place later. Raft paths already present in the installed layers are part of the view.

Run selected callbacks after the support step completes, once per recomputed print object, in stable object order and configured capability order. Placements that share a print object share its result. A completed step with zero installed layers delivers an empty view, including the support-disabled case when the step completes. An object skipped by the slicing pass receives no callback. Any selected `Contouring` callbacks run before `SupportMaterial`.

Only `HookEdit::Unchanged` is valid. Reject invalid edits, callback errors, and cancellation before publishing G-code.

## Rust destination

At `a9cdedc7f`, `support_material/project.rs::generate` produces a vector of `InstalledSupportLayer` values for each print object. `support_material/install_layers.rs::InstalledSupportLayer` holds layer metadata and footprints. `support_material/extrusion_path.rs::{SupportExtrusionEntity, SupportExtrusionPath}` holds path and collection data. These are the Rust representations of the upstream installed support result.

Replace the generic `SupportMaterial` event in `project_slice.rs::slice_plate_to_sink` after `support_material::generate` returns. Dispatch from that result before island ordering, support path simplification, and scheduling. Guard on hook selection before traversing layers or constructing a view. Verify byte-identical G-code for unattached, empty-selection, and unrelated-selection sessions.

Writable support and belt-brim projection are deferred. In Ares, the belt-brim plan is produced later in `gcode_emit/layers/schedule.rs`. Hosted views and retained checkpoints are also deferred.

## Verification sequence

1. Commit an old-API witness using a deterministic overhang project. Establish that the fixture produces support extrusion before the observer rejects the generic event. Run `cargo test --no-run` and all-target `ares-core` Clippy with `-D warnings` on the exact staged tree before each test commit. Run the committed witness under both official and seeded profiles and record its runtime result by exact test name.
2. Commit the inert typed declaration and verify all-target Clippy, export byte identity, and continued generic dispatch. Commit typed assertions separately, then run the committed failing-first tests under both profiles. Require the expected runtime failures on the generic event.
3. Commit production dispatch separately. Verify installed layer order, footprints and support paths, support and interface roles on a fixture that produces them, callback order after contouring, shared placements, an empty completed view, and rejected edits with an untouched output sink. Cover normal and tree support with public export checks.
4. Compare complete fixed-metadata exports against `a9cdedc7f` by `cmp` and SHA-256 for unattached, empty-selection, and selected `Unchanged` cases. Verify clean-tip plugin integrations, focused strict Native support controls, paired non-belt support and raft parity, formatting, both workspace Clippy modes, and WASM. Use pinned OrcaSlicer resources and fresh enum directories for the parity legs. Compare exact selected case names and terminal outcomes and require zero pass-to-fail transitions. Retain the generated artifacts outside the repository.
