# Web placement notices

Status: implemented the window-only placement checks shown before slicing:
`ObjectClashed` and the left/right extruder printable-range errors, the
IDEX/IQEX reserved-zone error and the post-slice `PrimeTowerOutside` warning.
Upstream: OrcaSlicer 2.5.5 `GLCanvas3D.cpp`, `3DScene.cpp`, `BuildVolume.cpp`,
`PartPlate.cpp`, `Plater.cpp`.

## 1. Upstream boundary

- `GLVolumeCollection::check_outside_state` (`3DScene.cpp:1442-1795`) walks every
  scene model-part volume against the current plate, not only the instances
  owned by that plate. It tracks objects by identity (`ModelObject*`), so two
  objects with the same name are both listed. A colliding volume or an instance
  with mixed inside/outside parts contributes its object to
  `partly_outside_objects`; a volume inside the bed but outside an extruder area
  contributes its filaments to that extruder's unprintable set.
- A volume completely below the bed is `Below`. A sinking volume (`bbox.min.z <
  SINKING_Z_THRESHOLD && bbox.max.z >= SINKING_Z_THRESHOLD`) uses
  `TriangleMesh::transformed_bounding_box(trafo, 0.0)` — the box of the part
  above the bed — also for the extruder-area tests.
- When `has_bed_exclude_volumes` is true, only collision-volume regions are
  merged into the per-extruder state: an instance intersecting a region is
  `Colliding` on a one-extruder machine and `Limited` on a multi-extruder one
  (`3DScene.cpp:1482-1500,1553-1590`).
- `construct_error_string` (`GLCanvas3D.cpp:1911-1922`) formats the partly-outside
  objects: `Following objects are laid over the boundary of plate or exceeds the
  height limit:\n<names>\nPlease solve the problem by moving it totally on or off
  the plate, and confirming that the height is within the build volume.\n`.
- `construct_extruder_unprintable_error` (`GLCanvas3D.cpp:1927-2028`) builds the
  left/right nozzle texts for automatic and manual filament maps, with
  `Left nozzle: X.., Y.., Z..` limits and the 3+ tool fallback. BBL printers show
  `Click here to regroup` (`NotificationManager.cpp:3622-3633`), opening the
  filament grouping dialog.
- `BuildVolume` classifies an extruder printable area as only `Rectangle` or
  `Circle` (`BuildVolume.cpp:94-173,450-482`); other shapes stay `Invalid` and
  count as inside. Extruder boxes have no lower Z limit (`bboxf.min.z() = -max`)
  and no upper limit when the bed height is 0.
- IDEX/IQEX reserved-zone placement is `Plater.cpp:11422-11436`: `Cannot slice:
  an object overlaps ...` / `Cannot slice: the prime tower overlaps ...`. It runs
  only in the window routes (`Plater.cpp:11525-11560,22960-23036`), never in the
  command-line `OrcaSlicer.cpp` path.
- `PrimeTowerOutside` (`GLCanvas3D.cpp:3789-3792`) is shown only when the plate
  has a slice result (`is_step_done(psWipeTower)`). It uses the real tower mesh
  after generation: the tower and brim are merged, the volume's transformed
  convex-hull box is turned into its axis-parallel polygon and compared against
  the build volume's bed / union of extruder areas (`3DScene.cpp:1408-1440`).
  Before slicing there is no tower notice. The estimate is used only for the
  IDEX/IQEX tower check (`PartPlate.cpp:1170-1246`).

## 2. Core boundary

`crates/ares-core/src/plater/placement.rs` returns `PlacementNotices`:

```rust
pub struct PlacementNotices {
    pub object_clashed: Option<String>,
    pub left_extruder_unprintable: Option<String>,
    pub right_extruder_unprintable: Option<String>,
    pub imex_error: Option<String>,
    pub regroup: bool,
}
```

`PlateValidation.placement_checks` is true only for the window session routes
(`validate_plater_*`, `slice_plater_*`); command-line and plain-file routes keep
it false and compute nothing for placement. On the window route `apply_plate`
runs the print-volume gate before resolving the configuration, using
`prepared_source(project, context, overrides)` for the edited printer settings;
this makes object print-volume states correct before `grouping`, `shrinkage` and
the manual filament map read `is_printable()`. The gate and instance check result
is kept, placement is computed from the full scene and the resolved config, then
that result either yields the `object_clashed` blocking error, another error, or
proceeds. The session validation route returns the placement-only outcome when
that rejection is `PartlyOutside`/`EmptyVolumeBeforeApply` with `object_clashed`
present; slice routes still reject on preparation. Command-line routes run the
gate before the resolve unchanged. There is no separate session error/placement
recomputation from the raw loaded project and no full-project placement helper.

`after_volume_checks` runs once at the original place, with no `Option`/`take`.
`state.rs` and `state/print_volume.rs` stay below 400 lines.

The placement walk is bounded as follows:

- the full scene (`scene: &Project`) supplies every object/instance/model-part
  volume, object identity indices and names, and collision-volume tests;
- the selected plate supplies its origin, shape, extruder settings, tower
  position and IMEX zones;
- `tower_is_printed` shares the exact `normalize_fdm_2` predicate from
  `options/project_fdm_normalization.rs` with the slicer, counts the plate's own
  unexpanded filaments (`get_extruders(true, false)`, mixed slot once; four
  configured slots with a one-colour object counts one), uses the plate's print
  sequence (`get_real_print_seq`) and its printable instance count; the tower
  estimate is then used only by `imex_error`.

`PrimeTowerOutside` is not part of `PlacementNotices`. On the window route only
(`gui_toolpath_outside_ok`), a successful slice computes it from the real
generated tower bottom/brim box against the printable bed or union of extruder
areas and carries `prime_tower_outside` through `ProcessedGCode` /
`SliceResult.primeTowerOutside`; command-line slices do not compute it.

`crates/ares-core/src/plater/placement/{extruders,text,tower,scene}.rs` own the
extruder text, automatic/manual filament-map conflict selection, tower footprint
and the all-scene volume walk. `print_volume/extruders.rs` classifies only
Rectangle/Circle, uses no lower Z bound, checks sinking volumes with the
above-bed box, and tests all vertices on non-rectangular beds (no sinking
filter). A rectangular bed always limits every nozzle area by its
`extruder_height`; the zero-bed-height no-upper-limit exception exists only for
non-rectangular beds. `scene::classify` runs the nozzle test only when the bed
state is `Inside`. `PlateValidationOutcome { warnings, placement }` is the
live-validation return value; validation errors carry placement in
`ValidationData.placement` (`SliceFailure.placement` in WASM JSON). `imex_error`
is a `SliceError::Validate` only on session routes.

## 3. Browser notices and Slice gating

`web/app/src/notifications/liveValidation.tsx` renders placement notices from the
same live-validation source/result id:

- `objectClashed`: `Error:\n<text>`, level error, `data-kind="object-clashed"`;
- `leftExtruder` / `rightExtruder`: `Error:\n<text>`, level error,
  `data-kind="left-extruder"` / `"right-extruder"`, with
  `Click here to regroup` when the printer is BBL (`placement.regroup`). It opens
  `PlateGroupingDialog` on the current plate through
  `openPlateGroupingDialog` and `state.plateGroupingDialog` rendered by `Shell`.
  If opening it fails, the error is shown as an `Error:\n<message>` notification
  instead of being swallowed.

`PrimeTowerOutside` is rendered by the slice-notice source after a slice result:
a warning card `Warning:\nThe prime tower extends beyond the plate boundary.`
(`data-kind="prime-tower-outside"`, level warning). Nothing is shown before
slicing and the warning disappears with the plate's slice result.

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

- Core `placement_validation`: command-line IDEX slice is not rejected; partly
  outside object list, duplicate-name objects, all-scene objects over two plates,
  colliding/sinking/height checks, left/right extruder texts and regroup flag,
  IDEX reserved-zone error in validation and slice, tower rule by plate filaments
  and sequence, extruder area shapes, and no pre-slice tower notice.
- A sliced project with a real tower outside the extruder union reports
  `prime_tower_outside` on the result, while validation does not.
- Web unit pins `liveValidationHasError`; `placementNotices.spec.ts` covers
  moving an object over the edge and back, the extruder error with its regroup
  link opening the grouping dialog and clearing after Auto/OK, the IDEX error
  blocking Slice plate and clearing after moving back, and the prime-tower
  warning appearing only after slicing.
