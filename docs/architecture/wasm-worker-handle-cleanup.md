# Web Worker WASM Handle Cleanup on Overwrite and Exception Unwind

## Boundary

- **Scope:** `web/packages/ares-wasm-js` worker handle ownership contract for `wasm-bindgen` objects (`PlaterSession`, `ResidentProject`, `SceneData`, `SliceOutput`, `VertexBuffers`).
- **Behavior:** Every allocated `wasm-bindgen` handle stored in or unpacked by the worker must be freed via `.free()` on overwrite of an existing slot, on explicit close, or on exception unwind during unpacking:
  1. `workerPlaterSource.ts`: all six `platerCreate*` paths free any existing `PlaterSession` (along with its retained plate viewers and snapshots) before storing the replacement under `sessionId`.
  2. `archiveImport.ts`: `importArchive` frees the newly created `PlaterSession` if `JSON.parse(session.importInfoJson())` throws, and frees any prior `PlaterSession` (plus plate viewers and snapshots) before storing under `request.sessionId`.
  3. `workerProjectSession.ts`: `projectSessionOpen` frees any prior `ResidentProject` stored under `sessionId` before replacing it (matching `workerCatalog.ts` `catalogCreate`).
  4. `workerScene.ts` (`sceneResult`) and `workerViewer.ts` (`processedResult`): free `SceneData` and `SliceOutput` in `try ... finally` blocks so any exception during buffer extraction or JSON parsing cannot leak the WASM handle.
- **Destinations:** `web/packages/ares-wasm-js/src/{workerPlaterSource.ts,archiveImport.ts,workerProjectSession.ts,workerScene.ts,workerViewer.ts}` and `web/scripts/worker-handle-cleanup.test.mjs`.

## Included vs Deferred

- **Included:** Deterministic `.free()` cleanup on overwrite and exception unwind across all worker session, archive import, scene, and slice output paths.
- **Deferred:** No changes to Rust `ares-wasm` exports or browser UI components.
