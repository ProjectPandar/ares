# Web App Plater-Edit Snapshot Rollback, Session Guards, and Rejection Handling

## Scope

Remaining browser adapter plater-edit modules and viewport/preview async queries:

- `web/app/src/state/plates.ts`
- `web/app/src/state/printable.ts`, `filamentAssignment.ts`, `colorPainting.ts`, `layerHeight.ts`, `spiralVase.ts`, `alignOps.ts`, `fillBedOps.ts`, `plateGrouping.ts`, `plateSequences.ts`
- `web/app/src/sidebar/ObjectSupportSettings.tsx`
- `web/app/src/viewport/useColorPainting.ts`, `ViewportView.tsx`, `gizmos.ts`, `instanceDrag.ts`
- `web/app/src/preview/LayerSlider.tsx`

## Failure Modes Closed

1. **Phantom undo snapshots on rejected plater edits:** `plates.ts`, `printable.ts`, `filamentAssignment.ts`, `colorPainting.ts`, `layerHeight.ts`, `spiralVase.ts`, and `ObjectSupportSettings.tsx` called `takeSnapshot(...)` before awaiting a worker edit without rolling back via `discardSnapshot()` on error, leaving bogus entries on the undo stack whenever the engine rejected an edit.
2. **Stale-session overwrites after async plater edits:** `plates.ts`, `printable.ts`, `spiralVase.ts`, `alignOps.ts`, `fillBedOps.ts`, `plateGrouping.ts`, and `plateSequences.ts` mutated store state or called `applyLayout(...)` after an `await` without verifying `useApp.getState().plater === plater`. In `fillBedOps.ts`, awaiting `plater.arrangeSettings()` preceded `takeSnapshot("Arrange")` without a post-await session check, and its `catch` wrote `arrangeError` regardless of session identity.
3. **Unhandled promise rejections on session disposal:** `useColorPainting.ts`, `ViewportView.tsx`, `gizmos.ts`, `instanceDrag.ts`, and `LayerSlider.tsx` fired `.then(...)` worker queries (`paintedFacets`, `layOnFacePlanes`, `boundingSphere`, `instanceFrame`, `loadPlateTicks`) without rejection handlers, producing unhandled rejections if the active `PlaterSession` was freed mid-flight.

## Included Behavior

- Route all snapshot-taking async edits in `plates.ts` through a shared `runPlaterEdit` helper that guards `!plater`, rolls back snapshots on error, and skips layout/selection writes when the session has changed.
- Add matching `try/catch` `discardSnapshot()` rollback and `useApp.getState().plater === plater` guards across `printable.ts`, `filamentAssignment.ts`, `colorPainting.ts`, `layerHeight.ts`, `spiralVase.ts`, `alignOps.ts`, `fillBedOps.ts`, `plateGrouping.ts`, `plateSequences.ts`, and `ObjectSupportSettings.tsx`.
- Attach `.catch(() => undefined)` (and session identity checks in `useColorPainting.ts`) to fire-and-forget viewport/preview worker queries.
