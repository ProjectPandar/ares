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

The app's `applyLayout` appends the drained notices to state and `TowerNotices`
renders them in `.notifications` beside `LoadWarning`/`SliceWarnings` with a
close button. Opening a session calls `selectPlate(0)` so the initial layout
(and its open-time notice) is applied.

## Layout cost

`layout()` previously rebuilt the complete tower config and recomputed the
footprint on every call. On the large-project-mesh dense fixture (75 MB,
about 1.17M triangles, two filaments), the reload took about 688 ms in the
native debug harness (`tower_probe`, 50-call average). A cached input hash
(typed settings entries, plates and instances, object options/transforms/
profiles/ranges/volumes, filament/slot edits, tower positions) now skips the
reload when none of those changed: repeated unchanged layout calls cost about
7.8 ms in the same debug harness (mostly config serialization; release/wasm
is smaller), and a typed-settings gate returns before even the hash when the
printer is a belt, the prime tower is disabled, or one filament needs no
smooth-timelapse/wrapping tower. Any change to settings, filaments, plates or
objects changes the hash and recomputes the fit.

## Shared plate membership

`hold_import` reloads plate membership through `reload_all_objects`
(`PartPlate.cpp:7490-7537,8690`) after project load, matching the GUI's
`load_from_3mf_structure`; a saved 3MF whose `<plate>` has no
`model_instance` (e.g. `cli-saved-unsliced-overrides/saved`) still places its
objects on their spatial plate before slicing.
