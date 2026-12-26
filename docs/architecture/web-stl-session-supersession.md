# STL Session Supersession Guard and Handle Cleanup

## Upstream Boundary

- `OrcaSlicer/src/slic3r/GUI/Plater.cpp:7149-7160` (`Plater::priv::load_model_objects`): loads and places a model onto the currently selected printer's bed, replacing any prior session for that model.

## Destination Boundary

- `web/app/src/state/stlSession.ts` (`openStlSession`, `openSession`)
- `web/scripts/app-state-guards.test.mjs`

## Included Behavior

1. Each `openStlSession` call passes a supersession predicate (`isLatest`) into `openSession` so an earlier preset-switch opening (`A`) that resolves after a newer opening (`B`) on the same file frees its stale `PlaterSession` instead of overwriting `platerB` and freeing `platerB`.
2. If any post-creation call (`setInstalledVendors`, `inheritPurgeMode`, `scene()`) throws after `createPlaterSession*WithProfiles` allocates a `PlaterSession`, the newly created handle is freed before rethrowing so no WASM handle leaks.
3. If supersession happens after `useApp.setState({ plater })` while `loadArrangeSettings` or `keepNozzleCount` is running, the superseded opening exits cleanly without freeing a session it no longer owns.

## Deferred / Unchanged Behavior

- Coalescing identical in-flight or already-opened `(file, selection, sources)` inputs remains unchanged.
