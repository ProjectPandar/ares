# Message-Queue Reply Recovery and Exact Scene Matrix Serialization

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Geometry.hpp:477` (`Geometry::Transformation::get_matrix`): exposes the exact 4×4 affine matrix in Eigen column-major layout without reconstructing axes by subtracting translation.
- `OrcaSlicer/src/slic3r/GUI/BackgroundSlicingProcess.cpp:110-112` (`SlicingProcessCompletedEvent::format_error_message`): surfaces unrecoverable background-thread failures to the UI instead of leaving operations stalled.

## Destination Boundary

- `crates/ares-wasm/src/scene.rs` (`column_major`)
- `web/packages/ares-wasm-js/src/workerErrors.ts` (`postResponse`)
- `web/packages/ares-wasm-js/src/worker.ts` (`processMessage`)
- `web/packages/ares-wasm-js/src/workerClient.ts` (`WorkerClient` constructor)

## Included Behavior

1. `crates/ares-wasm/src/scene.rs::column_major` delegates directly to `ares_core::Transform3d::to_column_major()` (`crates/ares-core/src/project/transform.rs:35`), avoiding `transform_point(axis) - transform_point(origin)` mantissa cancellation (~7 bits lost at bed coordinates `X, Y ~ 110..250`).
2. `postResponse` wraps `self.postMessage(response, transfer)`: if cloning/transferring a response throws (e.g. `DataCloneError`), it falls back to posting `{ id, ok: false, error }` without a transfer list (and catches secondary failures) so `processMessage` never rejects and `messageQueue` never wedges subsequent requests.
3. `WorkerClient` hooks `onmessageerror` alongside `onerror`, calling `#failAll(..., true)` so deserialization failures reject in-flight and future calls and trigger `onCrash` rather than hanging indefinitely.

## Deferred / Unchanged Behavior

- Request transfer ownership and FIFO message serialization order remain unchanged.
