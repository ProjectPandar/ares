# Web placement notices

Status: implemented the window-only placement checks shown before slicing:
`ObjectClashed`, the left/right extruder printable-range errors, the IDEX/IQEX
reserved-zone error, and `PrimeTowerOutside`. Upstream: OrcaSlicer 2.5.5
`GLCanvas3D.cpp`, `3DScene.cpp`, `BuildVolume.cpp`, `PartPlate.cpp`, `Plater.cpp`.

## 1. Upstream boundary

- `GLVolumeCollection::check_outside_state` (`3DScene.cpp:1442-1795`) classifies
  every printable model-part volume against the current plate's build volume and
  its per-extruder areas/heights (`BuildVolume.cpp:430-531`). A colliding volume
  or an instance with mixed inside/outside parts contributes to
  `partly_outside_objects`; a volume inside the bed but outside an extruder area
  contributes its filaments to that extruder's unprintable set.
- `construct_error_string` (`GLCanvas3D.cpp:1911-1922`) turns the partly-outside
  list into the `PlaterError` text:
  `Following objects are laid over the boundary of plate or exceeds the height limit:\n<names>\nPlease solve the problem by moving it totally on or off the plate, and confirming that the height is within the build volume.\n`
- `construct_extruder_unprintable_error` (`GLCanvas3D.cpp:1927-2028`) builds the
  left/right nozzle texts for automatic and manual filament maps, including the
  `Left nozzle: X.., Y.., Z..` limits, and the 3+ tool fallback. BBL printers show
  `Click here to regroup` on these two errors
  (`NotificationManager.cpp:3622-3633`); the callback opens the filament grouping
  dialog (`try_pop_up_before_slice(..., true)`).
- IDEX/IQEX reserved-zone placement is `Plater.cpp:11422-11436`:
  `Cannot slice: an object overlaps ...` / `Cannot slice: the prime tower
  overlaps ...`. It runs in both `update_background_process` (`Plater.cpp:11525-
  11560`) and `validate_current_plate` (`Plater.cpp:22960-23036`) and makes the
  plate unsliceable (`PartPlate::can_slice`).
- `PrimeTowerOutside` is `GLCanvas3D.cpp:3789-3792,12680-12682`; the tower footprint
  comes from the plate's tower estimate (`PartPlate.cpp:1170-1246`) and is tested
  against the plate's printable area/extruder areas
  (`3DScene.cpp:1408-1440`). Its `PlaterWarning` text is
  `Warning:\nThe prime tower extends beyond the plate boundary.`
- `Plater::validate_current_plate` pushes these notices independently of
  `Print::validate` (`Plater.cpp:23014-23036`). A validation error keeps its
  `ValidateError`; the placement notices can coexist.

## 2. Core boundary

`crates/ares-core/src/plater/placement.rs` returns `PlacementNotices`:

```rust
pub struct PlacementNotices {
    pub object_clashed: Option<String>,
    pub left_extruder_unprintable: Option<String>,
    pub right_extruder_unprintable: Option<String>,
    pub prime_tower_outside: bool,
    pub imex_error: Option<String>,
    pub regroup: bool,
}
```

`crates/ares-core/src/plater/placement/{extruders,text,tower}.rs` port the
extruder text, automatic/manual filament-map conflict selection, tower footprint
(`estimate_footprint` plus rotation and plate origin translation), and printable
area/union containment. `crates/ares-core/src/project_slice/state/
print_volume/extruders.rs` extends the existing `PrintVolume` classification with
the `extruder_printable_area`/`extruder_printable_height` states
(`BuildVolume::check_volume_bbox_state_with_extruder_areas` and
`check_object_state_with_extruder_areas`). Mesh geometry stays shared through
`Arc`; placement checks walk existing transformed hulls/vertices.

`PlateValidationOutcome { warnings, placement }` is the return value of the live
validation entries (`validate_plater_plate`, `validate_plater_with_profiles`,
and `validate_with_profiles_processed`). Placement is computed in the shared
`apply_plate` preparation before `Print::validate`, so slice and live validation
see the same result. `imex_error` is returned as a `SliceError::Validate` (no
link) and therefore blocks both live slice and direct session slice. Validation
errors carry placement in `ValidationData.placement` (`SliceFailure.placement` in
WASM JSON). `PartlyOutside`/`EmptyVolumeBeforeApply` are suppressed when
`object_clashed` is present, so a single partly outside object shows the detailed
`ObjectClashed` text rather than only the CLI boundary error; other validation
errors remain and carry the placement records beside them.

## 3. Browser notices and Slice gating

`web/app/src/notifications/liveValidation.tsx` renders placement notices from the
same live-validation source/result id:

- `objectClashed`: `Error:\n<text>`, level error, `data-kind="object-clashed"`;
- `leftExtruder` / `rightExtruder`: `Error:\n<text>`, level error,
  `data-kind="left-extruder"` / `"right-extruder"`, with
  `Click here to regroup` when the printer is BBL (`placement.regroup`). It opens
  `PlateGroupingDialog` on the current plate through
  `openPlateGroupingDialog` and `state.plateGroupingDialog` rendered by `Shell`;
- `primeTowerOutside`: `Warning:\nThe prime tower extends beyond the plate
  boundary.`, level warning, `data-kind="prime-tower-outside"`.

All cards use the existing `slice-warning` test id, close individually and keep
the per-result dismissal set. `liveValidationHasError` treats an error or any
object/extruder placement error as blocking: `Slice plate` is disabled and its
action refuses to run; the tower warning alone does not disable slicing,
matching `model_fits` in `GLCanvas3D.cpp:3819-3848`. Placement-only results are
stored and rendered (not cleared as empty validation). The slice-failure path
carries `placement` through `SliceFailureError` and `liveValidationFromSlice`.

Not in this slice: filament/nozzle compatibility and PLA/PETG (N2), exact
G-code/load envelopes (N4), and simplify/repair/painting notices (N6/N7).

## 4. Verification

- Core `placement_validation`: partly-outside object list, left/right extruder
  texts and regroup flag, IDEX reserved-zone error in validation and slice, and
  `PrimeTowerOutside` beside a validation error.
- Existing `live_validation` and `web` E2E cover the validation result path.
- Web unit pins `liveValidationHasError`; `placementNotices.spec.ts` covers
  moving an object over the edge and back, the extruder error with its regroup
  link opening the grouping dialog and clearing after Auto/OK, the IDEX error
  blocking Slice plate and clearing after moving back, and the prime-tower
  warning.
