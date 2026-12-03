# Observe overhangs detected for lift

## Source boundary

References use OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). In `src/libslic3r/Print.cpp:3545–3554`, the fresh-slice loop calls `PrintObject::detect_overhangs_for_lift()` after support and invokes `hook_after` for each object in `need_slicing_objects`. `hook_after` (`Print.cpp:3420–3423`) requires an active plugin and a transition from incomplete to done.

`PrintObject.cpp:930–960` gates detection on `set_started(posDetectOverhangsForLift)`, independently of the Z-hop mode. It clears prior geometry, computes `Layer::loverhangs` and `loverhangs_bbox` for layer indices from `raft_layers() + 1` onward, then marks the step done. An eligible recomputation can expose populated geometry even with Auto Z-hop disabled. A completed step with no overhang polygons still delivers a callback with empty geometry, including when the layer loop is empty. `Layer.hpp:179–180` defines the stored geometry and its bounds.

On the fresh route, equivalent objects that reuse another object's layers are left out of `need_slicing_objects` (`Print.cpp:3360–3380`). The loop marks those objects done without calling the detector or hook (`3545–3554`), then copies the shared overhang data (`3589–3594`). An already-done object also receives no callback. The cache branch has no hook call, including on its repair route that explicitly runs the detector (`3556–3585`).

## Rust hook contract

This is an [ARD-0112 extension](ard-0112-plugin-host.md#rewrite-rule-amendment) at the existing Ares callback position, following the [hook catalog](../plugin-system.md#slicing-steps) for the next uncovered `PrintObject` step. At `e54de5117`, `gcode_emit/orchestration/state.rs::build` constructs the `AutoLift` cache, and `gcode_emit/orchestration.rs` then dispatches the generic event before writing G-code. Replace that event with a typed `HookInput::DetectOverhangsForLift` that borrows the detector result. Expose print-object and layer identity, nominal layer Z, coordinate scale, and ordered object-local integer XY polygon rings as stored by the Rust detector.

Dispatch once per eligible recomputed print object in stable object and configured capability order. Shared placements use the producer result. Preserve empty layer slots and deliver the result for an eligible object even when every slot is empty. Eligibility follows the upstream recomputation route above, independently of hop mode. Ares currently skips building the travel-query cache when Auto Z-hop is disabled. For a selected observer on that route, run the same detector so the view contains the actual result. Continue gating the travel-query cache and its use on the existing motion settings.

Check selection before building the observation or doing detection work solely for that observation. `HookEdit::Unchanged` is the sole valid result. Invalid edits, callback errors, and cancellation stop slicing before G-code publication. With no plugin attached, emitted G-code must stay byte-identical. The scope is the read-only Rust callback. Writable geometry, downstream refresh, hosted projections, and retained checkpoints are deferred.

## Verification

Commit old-API witnesses for selected callbacks with Auto Z-hop both enabled and disabled. Use the stock P1S overhang fixture to establish observable Auto Lift motion before rejecting the generic callback. Verify the exact staged test tree with test compilation and all-target core Clippy, then run the committed failing-first witnesses in both parity lanes. Typed behavior coverage should distinguish empty completed geometry from a skipped object, prove the Auto-off view can be populated, and verify callback order and edit rejection before sink writes. Compare complete fixed-metadata G-code against `e54de5117` by `cmp` and SHA-256 and run the plugin suite and static checks after a separate dispatch commit.
