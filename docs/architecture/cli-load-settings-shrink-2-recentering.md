# CLI loaded-preset bed recentering

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) applies the
saved CLI printer’s bed geometry in `src/OrcaSlicer.cpp:4350-4713` when a
project is sliced with `--load-settings`.

* `:4350-4354` reads the current `printable_area`, the legacy
  `bed_exclude_area` polygon, and `printable_height` from the fully parsed
  print config. `:4372-4376` derives the current width, depth, and height
  from that config.
* `:4377-4382` substitutes the current width, depth, or height when the
  corresponding embedded old dimension is 0. `:4414-4443` then classifies
  the change for a BBL-family 3MF with positive old dimensions. If any old
  bed dimension is larger than the current dimension, the result is
  shrink-2 (`:4418-4425`). Otherwise, if either XY dimension grew, it is
  shrink-1 (`:4426-4431`); this branch depends only on the positive old
  dimensions and the XY comparison, not on exclusion equality or height
  equality. An equal-size bed with a changed nonempty exclusion is also
  shrink-2 (`:4432-4437`).
* `:4540-4600` computes each plate’s bounding box from its objects
  (`:4541`) and merges the stored wipe-tower footprint when the wipe-tower
  inputs exist (`:4544-4548`), the plate has printable instances
  (`:4550-4555`), sequencing allows a tower (`:4557-4563`), and the
  extruder or smooth-timelapse eligibility condition holds (`:4565-4571`).
  `wipe_tower_x/y` use `get_at(plate_index)` with entry-0 clamping
  (`:4573-4582`) before `:4592-4596` merges the footprint. The call is at
  `:4707-4708`.
* `:4602-4698` applies the per-plate placement and is called at `:4713`.
  `:4630-4633` derives the exclusion span from the first and diagonal points
  when at least four points exist. `:4635-4638` obtains the new grid origin
  with `compute_origin_using_new_size`
  (`src/slic3r/GUI/PartPlate.cpp:6019-6033`, where the grid stride includes
  the logical plate gap). For shrink-1 (`:4641-4652`), each plate’s world
  offset is the new bed center minus the old bed center, and plate 0’s offset
  becomes the wipe-tower shift for all plates. For shrink-2
  (`:4654-4678`), `:4656-4670` centers the plate’s object-and-tower box
  with `((width + exclusion_width) / 2, (depth + exclusion_depth) / 2)`,
  falling back to the bed midpoint on an axis when the exclusion grows and
  the box does not fit in the reduced printable span; `:4673-4675` computes
  the world translation and the plate-local wipe-tower shift
  `offset + cur_origin - new_origin`. `:4679` zeroes the translation Z
  component; `:4681` translates the plate instances. `:4683-4690` reads
  each plate’s wipe-tower anchor with `get_at(index)`, adds the wipe shift,
  and writes it back with `set_at(index)` so short vectors grow.
  `:4695-4696` resets the plate grid to the current bed. The emitted G-code
  config reads the resulting per-plate vectors in
  `src/libslic3r/GCode.cpp:8372-8374`.

The resulting placement changes both the instance coordinates in the ordered
G-code and the serialized `wipe_tower_x/y` vectors. The selected plate index
does not change the bed geometry operation.

## Ares boundary and shared implementation

`Project::with_3mf_profiles`
(`crates/ares-core/src/project/domain/profile_input/three_mf.rs`) captures
the embedded bed before installing the replacement settings and calls
`SavedCliBed::recenter` afterwards. The capture and recenter routines live in
`crates/ares-core/src/project/domain/profile_input/recenter.rs`:

* `Project::capture_cli_refresh_bed` records the embedded dimensions,
  exclusion points, zero-origin/admissibility flags, and belt compatibility
  before replacement settings are installed. Embedded dimensions are retained
  verbatim so zero entries can be substituted later.
* `SavedCliBed::recenter` reads the replacement printer geometry, substitutes
  zero old dimensions with the current dimensions as `OrcaSlicer.cpp:4377-4382`
  does, and classifies the changed bed. Shrink-2 dispatches the existing
  `recenter_shrunk_bed`, which uses `cli_shrink_tower_bounds`,
  `exclusion_center`, `plate_origin_at`, `shift_stored_plate_anchors`, and
  `translate_saved_plates`. Shrink-1 dispatches `translate_to_larger_bed`.
  Equal-size beds with a changed exclusion keep the existing
  exclusion-centering path.
* The same machinery is used by the CLI refresh path
  (`crates/ares-core/src/profiles/project_refresh.rs:218-233`).

The loaded-preset path must retain an embedded bed with zero dimensions so
substitution and classification still run. `recenter_changed_bed` must not
require equal exclusions or equal heights for shrink-1: Native substitutes
zero old dimensions (`OrcaSlicer.cpp:4377-4382`) and classifies XY growth
without those requirements (`:4426-4431`).

## Change

Keep `with_3mf_profiles` on the shared recenter path and correct its
loaded-preset classification:

1. Retain embedded dimensions without dropping the bed when any dimension is
   zero.
2. After reading the current geometry, substitute zero old width, depth, or
   height with the corresponding current dimension and require all substituted
   old dimensions to be positive before classification.
3. Classify shrink-2 when any old dimension exceeds the current dimension,
   preserving the existing structural admissibility checks. Otherwise
   classify shrink-1 when either XY dimension grew, without requiring equal
   exclusions or equal heights.
4. Keep shrink-2 object-and-tower recentering and shrink-1 wipe-tower anchor
   translation on the shared helpers, and keep equal-size changed-exclusion
   recentering unchanged.

The loaded-preset path uses the same placement implementation as the CLI
refresh path; the former standalone placement helper has been removed and no
second placement path remains.

## Scope and deferrals

Included: loaded machine/process/filament stock presets and embedded-script
projects on a BBL-family 3MF whose bed dimensions changed, including shrink-2
when any old dimension exceeds the current dimension, shrink-1 when an old XY
dimension is smaller and either XY dimension grew, zero or absent old
dimensions substituted from the current geometry, changed exclusions, changed
heights, absent active prime tower settings, persisted wipe-tower anchors,
and per-plate anchor growth.

The four observable shrink-2 cases are Creality Ender-3 presets on
`tests/parity/bbl-layer-object-labels/two-object.3mf` and Qidi Q1 Pro presets
on `tests/parity/mesh-edge-pairing/cube-control.3mf`, each at selections 0
and 1.

Unchanged: refresh-path slicing behavior outside the shared recenter,
equal-size changed-exclusion recentering, shared-extruder-area beds, direct
plater overrides, and sequential loaded-filament overlay behavior.

## Verification

Run the live Native-resaved parity tests under
`crates/ares-cli/tests/orca_parity/cli_slice_plates/` and the embedded-script
whole-file tests under `crates/ares-cli/tests/orca_parity/runner/` in both
official and seeded profiles before and after the production change. Check
exit status, streams, inventory, and normalized report, and compare every
ordered G-code byte with the generator line normalized. Run the existing
refresh prime-tower/bed-recenter and stock-preset controls to confirm no path
outside the shared recenter behavior moves.
