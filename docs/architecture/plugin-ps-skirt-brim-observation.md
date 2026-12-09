# Observe skirt and brim results

## Source boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/libslic3r/Print.cpp:3642–3655,3863–3909` enters `psSkirtBrim` on `set_started`, clears prior adhesion results, and generates brim and skirt as applicable. The callback takes no object and runs after `finalize_first_layer_convex_hull` and `set_done` (`3907–3909`), before `posSimplifyPath` (`3915–3926`). An already-completed print step does not fire. The step is outside the object-cache branch, so cached object geometry does not itself suppress a recomputed plate callback.

`src/libslic3r/Print.hpp:1156–1178` defines the skirt/brim collections, their group and instance membership, logical brim filament IDs, and the first-layer hull. `Print::finalize_first_layer_convex_hull` (`Print.cpp:4649–4659`) falls back to first-layer islands when there is no adhesion outline, then adds tower corners and forms the convex hull. No skirt or brim is required for completion. The lowest belt apron also contributes to the upstream hull (`Print.cpp:3877–3889`); belt bands and that hull contribution are deferred here.

## Rust hook contract

This [ARD-0112 extension](ard-0112-plugin-host.md#rewrite-rule-amendment) replaces the generic plate event in `project_slice/gcode_emit/orchestration.rs::emit_to_sink` at base `7790e7954`. It runs after tower observation, ordinary brim and skirt generation, and first-layer island collection, before the `SimplifyPath` callbacks. It lends one `HookInput::SkirtBrim` view per plate to the selected capabilities in configuration order, not one callback per group or object.

The view borrows ordinary `skirt::SkirtPlan` loops and group membership and `brim::BrimPlan` paths and applicable per-instance/combined group brims (`brim/types.rs`, `brim/combined.rs`). Keep planned path order, skirt mode, group and instance ownership, and stored brim tool identity where available. Paths remain in the producer's plate-frame integer XY with a millimeters-per-unit scale. They are not reconstructed from emitted moves. Borrow the existing first-layer convex hull from `footprint/first_layer.rs::first_layer_convex_hull`; it is not the separate axis-aligned first-layer bounds. With zero ordinary adhesion, both path views are empty and the hull still describes the existing footprint.

Check selection before traversing plans or computing the hull for observation. If the selected callback needs the hull earlier than writer initialization, reuse it in the writer. Leave the producers and the inactive export route unchanged; no plugin must mean byte-identical G-code. `HookEdit::Unchanged` is the only accepted result. Invalid edits, hook errors, and cancellation stop slicing before G-code publication. Belt bands, belt-apron hull parity, writable plans, regeneration, hosted projections, and retained checkpoints are out of scope.

## Verification

Commit old-API witnesses that establish actual skirt and brim extrusion for a per-object multicopy fixture and verify completed adhesion-free slicing with a no-skirt/no-brim cube. Require one callback per plate and compare full fixed-metadata G-code with and without the selected `Unchanged` observer before rejecting the generic event. Retain the no-plugin exports for later comparison with the dispatch tip, and cover empty selection. Compile the exact staged tests, run core all-target Clippy, and verify committed failing-first in official and seeded lanes.
