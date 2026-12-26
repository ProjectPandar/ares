# Web Worker Lifecycle, FIFO Serialization, and Handle Safety

## Upstream & Architecture Boundary

- Upstream source: `OrcaSlicer/src/slic3r/GUI/BackgroundSlicingProcess.{hpp,cpp}` (serialized background task execution and `SlicingProcessCompletedEvent` crash propagation).
- Existing Ares invariant: `web/packages/ares-wasm-js/src/workerProjectSession.ts:15` ("Synchronous operations run in Worker message order, including admission and viewer publication") and `web/packages/ares-wasm-js/src/workerCrash.ts` (HardCrash propagation).
- Destination boundaries:
  - `web/packages/ares-wasm-js/src/workerClient.ts`
  - `web/packages/ares-wasm-js/src/worker.ts`
  - `web/packages/ares-wasm-js/src/workerCatalog.ts`
  - `web/packages/ares-wasm-js/src/platerEdit.ts`
  - `web/packages/ares-wasm-js/src/workerPurgeMode.ts`
  - `web/packages/ares-wasm-js/src/workerNozzleCount.ts`
  - `web/packages/ares-wasm-js/src/platerSessionHandle.ts`

## Root Causes

1. `WorkerClient.terminate()` terminates the underlying worker without rejecting in-flight `#pending` promises or recording closed state, leaving in-flight and subsequent callers hanging indefinitely.
2. `WorkerClient` `worker.onerror` rejects current `#pending` entries without recording `#crash` or invoking `onCrash`, so subsequent calls post to a dead worker and hang indefinitely.
3. `WorkerClient.send()` inserts into `#pending` before `postMessage`, leaking the entry if `postMessage` throws synchronously.
4. `worker.ts` assigns an `async` handler directly to `self.onmessage` with no FIFO queue, allowing concurrent messages (such as `platerFree` or `platerEdit`) to interleave while `platerSlice` / `platerSliceWithProfiles` / `sliceProject` is suspended at `await`, leaking `VertexBuffers` or caching stale plate viewers.
5. Worker maps use unchecked `!` assertions on `sessions.get(id)` / `catalogs.get(id)` / `snapshots.get(id)` so double-free or post-free calls throw raw `TypeError` instead of clean closed-handle errors; self-inherit (`previous === sessionId`) in `workerPurgeMode.ts` and `workerNozzleCount.ts` aliases `&mut self` and `&PlaterSession` in `wasm-bindgen`; and `PlaterSessionHandle.takeSnapshot()` drops its returned promise without a rejection handler.

## Included Behavior

- Reject in-flight and future `WorkerClient` requests on `terminate()` and `worker.onerror`, propagate `onCrash` on `worker.onerror`, and clean up `#pending` on synchronous `postMessage` throws.
- Serialize `worker.ts` `self.onmessage` execution onto a single FIFO promise chain.
- Make `platerFree` and `catalogFree` idempotent, return explicit closed-handle errors for freed sessions/catalogs/snapshots, guard self-inherit in `workerPurgeMode.ts` and `workerNozzleCount.ts`, and suppress unhandled rejections on fire-and-forget `PlaterSessionHandle.takeSnapshot()`.

## Deferred / Out of Scope

- Changing `ares-core` slicing or `ares-wasm` Rust signatures.
- Adding worker restart / auto-respawn policy (owned by the browser app shell).
