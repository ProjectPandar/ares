# Web prime-tower notices, error propagation, and layout cache

Status: Accepted slice specification.

## Error propagation

`PlaterSession::reload_wipe_tower_positions` can fail on invalid tower
configuration tokens (`DynamicPrintConfig`/config serialization) or malformed
non-finite/out-of-range model geometry while evaluating plate membership and
the footprint (`PartPlate::estimate_wipe_tower_footprint` /
`estimate_wipe_tower_polygon`). No error is discarded: `ares-wasm::layout`
returns `Result<String, JsValue>` and maps the error with `js_error`;
`PlaterSession::from_import` returns `Result<Self, SliceError>` and the
project/geometry import branch propagates it. `setPlateSpiralMode` also
propagates `layout()`'s error.

## Stored or fitted position

`PlaterSession::edits_with_reloaded_towers` is the single helper for the
reload-fitted tower positions (`edits()` already preserves a stored session
edit; the helper replaces it only when the fitted position differs). Session
slicing and `save_with_config` both use it; no second `wipe_tower.is_some()`
branches remain.

## Relocation notices

`GLCanvas3D.cpp:3647-3661` notices are produced from `WipeTowerRelocation`:
when a stored position changed and `relocation.moved`, `shown_towers` queues
`TowerMoveNotice { plate: plate_id + 1, overlaps_objects }` once per move.
`ares-wasm::layout` drains the queue into `wipeTowerNotices`
(`{plate, overlapsObjects, level, text}`), with the original texts:

- overlap (`level: "warning"`): `The prime tower on plate N no longer fits
  where it was placed. There is no free space left on the plate for it, so it
  was moved onto an object.`
- free space (`level: "regular"`): `The prime tower on plate N no longer fits
  where it was placed, so it was moved to free space on the plate.`

The app's `applyLayout` merges drained notices by text: a repeated move with
the same text replaces the existing notice in place (a new id is assigned only
for a new text), matching `NotificationManager::activate_existing`. `TowerNotices`
renders them in `.notifications` beside `LoadWarning`/`SliceWarnings` with a
close button. Opening a session calls `selectPlate(0)` so the initial layout
(and its open-time notice) is applied.

## Layout cost

`layout()` always recomputes the tower fit, without an input hash: the hash
was incomplete (`Instance::printable`, plate print sequence, tool changes per
layer, raw `filament_is_mixed`/`filament_mixed_components` could change the
result without changing the key). Release native and browser measurements on
the 1.17M-triangle `large-project-mesh` dense project are recorded below.

## Shared plate membership

`hold_import` reloads plate membership through `reload_all_objects`
(`PartPlate.cpp:7490-7537,8690`) after project load, matching the GUI's
`load_from_3mf_structure`; a saved 3MF whose `<plate>` has no
`model_instance` (e.g. `cli-saved-unsliced-overrides/saved`) still places its
objects on their spatial plate before slicing.
