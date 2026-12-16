# CLI loaded-preset larger-bed per-plate recentering

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) classifies the
loaded bed size in `src/OrcaSlicer.cpp:4414-4431` for a BBL-family 3MF:

* `:4418-4424` selects shrink 2 when any old bed dimension is larger than the
  current dimension.
* Otherwise `:4426-4431` selects shrink 1 when either old XY dimension is
  smaller than the current XY dimension. The larger-bed classification does
  not require equal exclusions, equal heights, or an active wipe tower.

`translate_models` (`:4602-4698`) runs per plate. For shrink 1, `:4634-4652`
uses each plate's old grid origin and computes its new grid origin with
`compute_origin_using_new_size(index, current_width, current_depth)`
(`src/slic3r/GUI/PartPlate.cpp:6020-6029`; the grid stride includes the
logical plate gap). It forms:

* `cur_center = cur_origin + (old_width / 2, old_depth / 2)`
* `new_center = new_origin + (current_width / 2, current_depth / 2)`
* `offset = new_center - cur_center`

Plate 0 stores `wipe_offset = offset`, and every plate reuses that same wipe
offset while translating its instances by its own `offset` (`:4648-4652,
:4681`). The world translation therefore includes both the center delta and
the change in per-plate grid origin.

After translating the plate, `:4683-4690` reads `wipe_tower_x/y` with
`get_at(index)` (out-of-range clamps to entry 0 and observes earlier writes in
the same loop), adds the stored `wipe_offset`, and writes with
`set_at(..., index, 0)`. Setting a later index grows a short vector by copying
the current entry 0: with a one-entry vector `[x0]` and two plates, plate 0
writes `x0 + offset` and plate 1 reads the moved entry 0 before writing
`x0 + 2 * offset`. `src/libslic3r/GCode.cpp:8371-8373` emits the selected
plate's `get_at(plate_index)` scalar and the serialized per-plate vector.

## Ares boundary and shared implementation

The `--load-settings` composition entry is
`Project::with_3mf_profiles`
(`crates/ares-core/src/project/domain/profile_input/three_mf.rs:211-233`).
It captures the embedded bed with `capture_cli_refresh_bed`, installs the
resolved typed and raw configs, and calls `SavedCliBed::recenter`.

`SavedCliBed::recenter`
(`crates/ares-core/src/project/domain/profile_input/recenter.rs:51-117`)
computes `frame_compatible` and `same_exclusion`, then dispatches changed
dimensions to `recenter_changed_bed` (`:127-151`). That helper currently:

* routes any reduced dimension to `recenter_shrunk_bed`; and
* reaches `translate_to_larger_bed` only when width/depth did not shrink,
  `comparable` (frame compatibility and equal exclusions) holds, and height
  equals the old height.

`translate_to_larger_bed` (`:226-242`) already computes each plate's old and
new grid origin with `plate_origin_at`, translates saved instances by the
per-plate origin delta plus the center delta, and calls
`shift_stored_plate_anchors` (`:275-307`) with the repeated plate-0 offset and
extension enabled. `shift_stored_plate_anchors` grows raw and typed anchor
vectors by copying entry 0 for each new slot, matching `get_at`/`set_at`.
`translate_plate` (`:309-328`) is the single-plate path.

For `--load-settings`, the embedded two-plate fixture has a `220x220` bed and
height `250`, while loaded stock profiles can enlarge the bed with a different
exclusion and printable height. Those inputs fail the `comparable` and equal
height conditions, so the shared larger-bed placement routine is not selected
even though width and depth grew.

## Change

In `SavedCliBed::recenter` / `recenter_changed_bed`:

1. Preserve shrink 2 for any old dimension larger than the current dimension,
   including the structural frame-compatibility check.
2. For a non-shrinking size change, select the larger-bed path when either XY
   dimension grew and the frame is compatible, without requiring equal
   exclusions or equal printable height. Do not select it when only height
   changed.
3. Dispatch directly to the shared `translate_to_larger_bed`; do not add a
   second origin or anchor implementation. Remove the `comparable` field now
   that it no longer decides larger-bed classification.

The existing shared helpers remain responsible for per-plate grid origins,
instance translation, stored wipe-anchor growth, typed vector updates, and
raw config serialization.

## Scope and deferrals

Included: loaded stock machine/process/filament presets on BBL-family 3MFs
with a rectangular embedded bed at the origin whose current width or depth is
larger than the embedded bed, including changed exclusions, changed printable
heights, empty exclusion lists, single-plate larger beds, and multi-plate
vector growth.

Unchanged: shrink-2 recentering, equal-size changed-exclusion recentering,
shared-extruder-area beds, direct plater overrides, sequential loaded-filament
overlay behavior, and non-rectangular or belt-printer beds.

## Verification

Add live Native-resaved parity tests for the loaded Kobra 3 and X1 Carbon stock
presets on `tests/parity/custom-gcode-overview/two-plates.3mf` at selections
0, 1, and 2. Each test compares Native and Ares exit status, streams,
inventory, result report, and every emitted G-code file with only the generator
line normalized, covering per-plate instance coordinates, the selected plate
scalar, and both serialized `wipe_tower_x/y` vector entries. Run the module in
both official and seeded lanes, and keep the existing loaded-preset and
refresh controls unchanged.
