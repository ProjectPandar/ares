# CLI loaded-preset shrink-2 bed recentering

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) applies the
saved CLI printer’s bed geometry in `src/OrcaSlicer.cpp:4350-4713` when a
project is sliced with `--load-settings`.

* `:4350-4354` reads the current `printable_area`, the legacy
  `bed_exclude_area` polygon, and `printable_height` from the fully parsed
  print config.
* `:4373-4382` substitutes the current dimension when an embedded old
  dimension was not recorded, then `:4414-4443` classifies the change. If any
  old bed dimension is larger than the current dimension, the result is
  shrink-2. Otherwise, if either XY dimension grew, it is shrink-1. An
  equal-size bed with a changed nonempty exclusion is also shrink-2. The
  shrink-2 classification does not require equal exclusions, equal heights,
  or an active prime tower.
* `:4539-4597` computes each plate’s bounding box from its objects and merges
  the stored wipe-tower footprint when the wipe-tower inputs exist, the plate
  has printable instances, sequencing allows a tower, and the extruder or
  smooth-timelapse eligibility condition holds. `wipe_tower_x/y` use
  `get_at(plate_index)` with entry-0 clamping before `:4592-4596` merges the
  footprint.
* `:4621-4697` applies the per-plate placement. `:4630-4633` derives the
  exclusion span from the first and diagonal points when at least four points
  exist. `:4637` obtains the new grid origin with
  `compute_origin_using_new_size` (`src/slic3r/GUI/PartPlate.cpp:6020-6029`,
  where the grid stride includes the logical plate gap). For shrink-2,
  `:4655-4673` centers the plate’s object-and-tower box with
  `((width + exclusion_width) / 2, (depth + exclusion_depth) / 2)`, falling
  back to the bed midpoint on an axis when the exclusion grows and the box
  does not fit in the reduced printable span. `:4673-4675` computes the world
  translation and the plate-local wipe-tower shift
  `offset + cur_origin - new_origin`; `:4681` translates the plate instances.
  `:4683-4690` reads each plate’s wipe-tower anchor with `get_at(index)`,
  adds the wipe shift, and writes it back with `set_at(index)` so short
  vectors grow. `:4695-4696` resets the plate grid to the current bed.
  The emitted G-code config reads the resulting per-plate vectors in
  `src/libslic3r/GCode.cpp:8371-8373`.

The resulting placement changes both the instance coordinates in the ordered
G-code and the serialized `wipe_tower_x/y` vectors. The selected plate index
does not change the bed geometry operation.

## Ares boundary and shared implementation

The `--load-settings` entry is `Project::with_3mf_profiles`
(`crates/ares-core/src/project/domain/profile_input/three_mf.rs:224-246`).
It currently calls `shrink_to_new_bed_offset`
(`crates/ares-core/src/project/domain/profile_input.rs:130-183`) and
`shift_wipe_tower` (`:247-270`). That helper centers the plain model bbox on
the bed midpoint and shifts only entry 0 of the wipe-tower vectors; the
adjacent comment marks the shared-center, exclusion-area, and
wipe-tower-inclusive-bbox refinements as deferred.

The shared retained-bed implementation already exists in
`crates/ares-core/src/project/domain/profile_input/recenter.rs`:

* `Project::capture_cli_refresh_bed` (`:24-48`) records the embedded
  rectangle, exclusion points, zero-origin/admissibility flags, and belt
  compatibility before replacement settings are installed.
* `SavedCliBed::recenter` (`:51-126`) classifies old/current dimensions and
  dispatches the existing `recenter_shrunk_bed` (`:143-180`), which uses
  `cli_shrink_tower_bounds`, `exclusion_center`, `plate_origin_at`,
  `shift_stored_plate_anchors`, and `translate_saved_plates`.
* The same machinery is used by the accepted CLI refresh path
  (`crates/ares-core/src/profiles/project_refresh.rs:218-233`).

`SavedCliBed::recenter` currently accepts a changed size only when
`same_exclusion` and `height == old_height` hold, and its shrink-2 branch also
requires `has_cli_recenter_inputs` (an enabled tower or belt). Those gates
prevent a loaded-preset shrink-2 bed from reaching the shared recenter
routine even though upstream classifies it independently of those conditions.

## Change

Route `with_3mf_profiles` through the existing recenter path instead of
adding a second implementation:

1. Capture the embedded bed before replacing the typed settings or raw map,
   using the shared `capture_cli_refresh_bed` helper.
2. After installing the resolved typed settings and merged raw config, call
   `SavedCliBed::recenter(project, plate, enable_timelapse)`.
3. Generalize `SavedCliBed::recenter`’s changed-dimension classification:
   separate structural admissibility (recorded rectangle, zero origin, belt
   compatibility, no shared extruder area) from `same_exclusion`. When any
   old dimension is larger than the current dimension, dispatch shrink-2
   without requiring equal exclusions, equal height, or `has_cli_recenter_inputs`.
   Keep the existing shrink-1/larger-bed and equal-size exclusion branches
   behaviorally unchanged for their focused tests.
4. Remove the replaced `shrink_to_new_bed_offset` helper and its accompanying
   deferred-refinement comment.

The shared helpers remain the single implementation: exclusion span/center
selection, object-and-tower bounds, per-plate grid origin, translation, and
stored anchor growth all come from `recenter.rs` and its existing callers.

## Scope and deferrals

Included: loaded machine/process/filament stock presets on a BBL-family
single-plate 3MF with a rectangular embedded bed whose old dimensions exceed
any current dimension, including changed exclusions, changed heights, absent
active prime tower settings, persisted wipe-tower anchors, and per-plate
anchor growth. The four observable cases are Creality Ender-3 presets on
`tests/parity/bbl-layer-object-labels/two-object.3mf` and Qidi Q1 Pro presets
on `tests/parity/mesh-edge-pairing/cube-control.3mf`, each at selections 0
and 1.

Unchanged: refresh-path placement and prime-tower behavior, equal-size
changed-exclusion recentering, larger-bed translation (tracked separately),
shared-extruder-area beds, direct plater overrides, and sequential
loaded-filament overlay behavior.

## Verification

Add live Native-resaved parity tests under
`crates/ares-cli/tests/orca_parity/cli_slice_plates/` that execute each case
in Native and Ares, check exit status, streams, inventory, and the normalized
report, and compare every ordered G-code byte with the generator line
normalized. Run them in both official and seeded lanes before and after the
production change, and run the existing refresh prime-tower/bed-recenter and
stock-preset controls to confirm no path outside the shared recenter behavior
moves.
