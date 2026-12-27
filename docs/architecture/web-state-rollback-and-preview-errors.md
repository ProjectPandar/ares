# Undo Snapshot Rollback, Stale-Session Guards, and Preview Error Handling

## Upstream Boundary

- `OrcaSlicer/src/slic3r/GUI/Plater.cpp:15260-15381` (`Plater::priv::take_snapshot` / `UndoRedo::Stack`): a failed or cancelled edit must not leave a phantom no-op snapshot on the undo stack.
- `OrcaSlicer/src/slic3r/GUI/GCodeViewer.cpp:1765-1821` (`GCodeViewer::update_moves_slider`, `refresh`): viewer queries against an invalidated or terminated preview must not leave unhandled rejections.

## Destination Boundary

- `web/app/src/state/arrange.ts` (`arrange`)
- `web/app/src/state/plates.ts` (`autoOrient`)
- `web/app/src/state/clipboard.ts` (`cutObjects`, `pasteClipboard`, `cloneObjects`, `deleteSelection`)
- `web/app/src/state/assemble.ts` (`assembleSelection`)
- `web/app/src/preview/PreviewPage.tsx` (`useViewColors`)
- `web/app/src/preview/MovesSlider.tsx` (`MovesSlider`)

## Included Behavior

1. `arrange`, `autoOrient`, `assembleSelection`, `cutObjects`, `pasteClipboard`, `cloneObjects`, and `deleteSelection` discard their pre-edit undo snapshot via `discardSnapshot()` whenever the engine call fails (matching `cutOps.ts`, `fillBedOps.ts`, `platerOps.ts`, `alignOps.ts`, `partsOps.ts`, and `spiralVase.ts`).
2. Each of those async edits checks `useApp.getState().plater === plater` after awaiting before applying the returned layout or mutating selection/error state, preventing a superseded session from overwriting a newly opened project.
3. `PreviewPage.tsx` (`viewColors`) and `MovesSlider.tsx` (`movesSlider`, `movesHigher`) attach rejection handlers so an engine crash, termination, or concurrent viewer invalidation does not trigger unhandled Promise rejections.

## Deferred / Unchanged Behavior

- Snapshot naming, undo/redo stack depth, and preview slider navigation semantics remain unchanged.
