# Observe wipe tower results and tool order

## Source boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/libslic3r/Print.cpp:3598–3629` clears the previous tool order and tower data when `psWipeTower` starts. The step assigns print-wide tool order for a non-sequential print, with tower generation when enabled. A sequential print without a tower completes with empty print-wide data. The callback runs after `set_done(psWipeTower)` with no object identity. An already-done step bypasses the completion block.

`src/libslic3r/Print.hpp:900–920` defines `WipeTowerData` with a reference to `ToolOrdering`, optional priming, layer-ordered tool changes and optional final purge. `src/libslic3r/GCode/WipeTower.hpp:113–155` defines `ToolChangeResult` with Z, tool IDs, preview extrusions and a wipe path. `GCode/ToolOrdering.hpp::ToolOrdering` owns the layer tools and the order consumed by export.

## Rust hook contract

This is an [ARD-0112 extension](ard-0112-plugin-host.md#rewrite-rule-amendment) at the existing Ares callback position. At base `6bbf8b859`, `gcode_emit/orchestration.rs::emit_to_sink` dispatches a generic `WipeTower` event immediately after `layers::build_schedule` completes and before ordinary brim planning consumes the tower exclusions. Replace that event with a `HookInput::WipeTower` view borrowing `Schedule::tool_ordering` and optional conventional `wipe_tower::Data`.

The callback observes one completed result per plate in configured capability order. The tool order exposes nominal layer Z and ordered tool IDs. The conventional tower exposes priming, layer-grouped transitions and final purge in materialized order. Expose the stored transition Z and from/to tools, preview extrusion paths and wipe points in the result's native coordinate frame. A print with tool order alone receives the populated tool order and no tower. Sequential completion with empty print-wide data still receives a callback. Its view is empty even though Ares maintains an internal inventory for emission.

Check selection before traversing the results. `HookEdit::Unchanged` is the sole valid result. Reject invalid edits, callback errors and cancellation before G-code publication. With no plugin attached, G-code must stay byte-identical. Belt purge data, writable plans, regeneration, hosted projections and retained checkpoints are deferred.

## Verification

Commit old-API witnesses for a multitool print with observable tower output and a non-sequential print with tool order but no tower. Both must reach the missing typed view after successful exports. Retain full fixed-metadata no-plugin G-code for comparison and cover empty selection. Verify the exact staged tree with test compilation and core all-target Clippy. Run the committed failing-first tests in official and seeded lanes. A later dispatch slice should also verify the sequential empty view and compare full exports to the accepted base with `cmp` and SHA-256.
