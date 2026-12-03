# Observe curled extrusion estimates

## Source boundary

References use OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). `src/libslic3r/Print.cpp:3455–3464` places `posEstimateCurledExtrusions` after `PrintObject::estimate_curled_extrusions` in the post-perimeter loop. The `hook_after` helper at `Print.cpp:3420–3423` requires the step to become done. `PrintObject.cpp:1031–1056` leaves `set_done(posEstimateCurledExtrusions)` commented out, so the recomputing upstream route does not deliver that callback.

`src/libslic3r/Support/SupportSpotsGenerator.cpp:132–186` stores ordered lines and their curl heights in `Layer::curled_lines` (`Layer.hpp:155`, `Line.hpp:217–225`). `src/libslic3r/GCode/ExtrusionProcessor.hpp:452–463` builds its overhang query from the preceding layer's lines.

## Rust hook contract

This [ARD-0112 extension](ard-0112-plugin-host.md#rewrite-rule-amendment) follows the [hook catalog](../plugin-system.md#slicing-steps) and the existing Ares callback position. In B76 (`394163255`), `project_slice.rs::slice_plate_to_sink` calls `curl_estimation::estimate` after support and island ordering. It dispatches the generic curl event before path simplification. Replace that event with a typed `HookInput::EstimateCurledExtrusions` that borrows the ordered per-layer result. Expose print-object and layer identity, nominal layer Z, the object-local integer XY endpoints, the coordinate scale, and the curl height in millimeters. Preserve the ordering of layers and stored segments. Earlier callbacks retain their order relative to this point in Ares.

Check hook selection before traversing layers or building a view. Call selected observers once per eligible print object in stable object and configured capability order. Shared placements share the result. Preserve the current eligibility rule, which dispatches when the estimator returns layer slots for an object. A layer slot can contain an empty line slice. `HookEdit::Unchanged` is the sole valid result. Reject invalid edits, callback errors, and cancellation before G-code publication.

The estimator and its motion consumers retain their existing behavior. With no plugin attached, emitted G-code must stay byte-identical. Writable estimates, downstream refresh and invalidation, retained checkpoints, and hosted projections are deferred.

## Verification

Commit a public API witness that establishes a curl-related extrusion speed effect before rejecting the generic event. Verify the exact staged test tree with test compilation and all-target core Clippy. Run the committed failing-first witness under the official and seeded profiles. The typed assertions cover ordered layer data, populated and empty slots, eligible and skipped objects, callback order and rejected edits with an untouched sink. Commit production dispatch separately. Run the clean-tip plugin suite, compare complete fixed-metadata exports against the B76 base by `cmp` and SHA-256, and check formatting, workspace all-target Clippy, and WASM.
