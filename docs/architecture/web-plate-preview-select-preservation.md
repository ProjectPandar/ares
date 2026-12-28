# Plate Preview Retention Across Plate Selection

## Upstream Boundary

- `OrcaSlicer/src/slic3r/GUI/PartPlate.cpp:4761` (`PartPlateList::select_plate`): switches the active plate index without invalidating any plate's cached `m_gcode_result`.
- `OrcaSlicer/src/slic3r/GUI/Plater.cpp:18185-18189` (`Plater::update_slicing_context_to_current_plate`): binds the preview to the newly selected plate's latest slice result when present.

## Destination Boundary

- `web/packages/ares-wasm-js/src/platerEdit.ts` (`handlePlaterEdit`)
- `web/scripts/worker-plate-preview-and-queue.test.mjs`

## Included Behavior

1. `handlePlaterEdit` keeps all cached per-plate `VertexBuffers` and the active preview viewer intact when handling `{ op: "selectPlate", index }`, alongside `{ op: "copySelection" }`.
2. Switching between sliced plates (`plater.preview(plate)` followed by `plater.selectPlate(index)` in `web/app/src/state/plates.ts:14-24`) preserves both plates' cached viewers so subsequent `viewRange`, `viewColors`, `movesSlider`, and `movesHigher` queries succeed without re-slicing.

## Deferred / Unchanged Behavior

- All mutating `PlaterEdit` operations continue to invalidate plate viewers (`dropPlateViewers`), and `setPlateTicks` continues to drop only its own plate (`dropPlateViewer(sessionId, plate + 1, true)`).
