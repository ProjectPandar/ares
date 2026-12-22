# Fill bed with copies and instances on the plater session

Every `file:line` is at OrcaSlicer v2.5.0-beta `40ecc66f`. The object menu's fill-bed
actions arrange the selected object and append copies to fill the current plate.
`web-plater-instance-copies.md` and `web-plater-number-of-instances.md` deferred
"Fill bed with copies" and "Fill bed with instances"; this slice ports the model and
arrangement work and leaves the web/wasm wiring for the session API rollout.

## Upstream boundary

- **`Plater::fill_bed_with_copies` / `fill_bed_with_instances`** (`Plater.cpp:19417-19433`)
  snapshot, then replace the arrange job with `FillBedJob` (`instances = true` for instances).
  The job is a GUI job: there is no CLI fill-bed mode.
- **`FillBedJob::prepare`** (`FillBedJob.cpp:41-232`):
  - `select_plate_by_obj(object, sel_id)` selects the plate holding the selected instance;
    a missing object/instance or an object with no selected printable instance produces no
    candidates and is a no-op.
  - Every instance on every object is turned into an arrange polygon
    (`get_instance_arrange_poly`, bed-exclusion nozzle ids for the selected plate). The
    selected object's printable instances become `m_selected` with `priority = 1`. Every other
    instance whose transformed-polygon bounding box is inside the current plate's shape box is
    made plate-local (`bed_idx = 0`, row/column untouched, translated by the plate stride);
    instances outside the plate go to `m_locked` and do not affect the fill.
  - Wrapping detection and bed-exclusion regions are added to `params.excluded_regions`
    (one bed, 1 mm gap) and to `m_unselected` (16 beds). The bed polygon comes from
    `get_bed_shape(config)`.
  - The fill polygon is `m_selected.front().poly` optionally offset by
    `min_obj_distance / 2`; its area is measured in mm². Fixed area is the applicable
    `m_unselected` area on the current plate plus `m_selected.len() * poly_area`. The candidate
    count is `(bed_area - fixed_area) / poly_area` (integer truncation, never negative).
  - Each candidate clones the selected instance's arrange polygon, takes the fill polygon,
    starts unarranged (`bed_idx = MAX_PLATES_COUNT`), and carries a setter.
  - The setter either adds a copy of the template instance to the selected object
    (`m_instances`) and applies the arrangement result to it, or clones the selected object
    via `Model::add_object` (`new_clone` keeps object settings and all instances, with fresh
    ids), renames it `name + " " + itemid`, and applies the result to every instance of the
    clone.
- **`FillBedJob::process`** (`FillBedJob.cpp:234-340`):
  - Updates arrange params, adds the extrusion-calibration keep-out on Bambu Lab printers with
    `scan_first_layer`, inflates selected/unselected items, and shrinks the bed points with
    `get_shrink_bedpts`.
  - Final alignment is disabled for Bambu Lab vendors (`params.do_final_align = !is_bbl`).
  - More than 100 selected items uses the empty-cell grid path: fixed unselected objects and
    already-selected items become local occupied boxes inflated by `max(0, inflation)`; the
    grid starts at `step/2` in the plate build volume, skips overlapping cells and, when there
    are no conditional bed exclusions, the plate's exclusion boxes; candidates take the cell
    centers in order or `UNARRANGED` when the grid is exhausted.
  - Otherwise `arrangement::arrange(m_selected, m_unselected, m_bedpts, params)` packs the
    selected object and candidates together; items that do not fit stay unarranged.
- **`FillBedJob::finalize`** (`FillBedJob.cpp:342-441`):
  - A canceled/errored job or an empty selection changes nothing.
  - Apply only when at least one candidate (`priority == 0`) landed on bed 0. For every
    selected item on bed 0, map bed 0 to the current plate, restore the plate grid offset
    (`move_to_plate` semantics), then run the setter. Items not on bed 0 are skipped and their
    setter is not called.
  - New objects are appended after the model update; new instances of the selected object are
    tracked for the object tree refresh. The job returns the number of placed candidates.

## Ares destination

- **`PlaterSession::fill_bed_with_copies((object, instance), settings)`** and
  **`fill_bed_with_instances((object, instance), settings)`** return
  `Result<usize, SliceError>`, the number of appended objects/instances (placed candidates).
  `settings` supplies the current canvas arrange options like `arrange`; the current plate's
  print sequence and object skirt offset feed `arrange_params`.
- Missing objects/instances return `InvalidInput`. Objects with no printable selected
  instance, zero candidate capacity, or no candidate that fits return `Ok(0)` and leave the
  model untouched.
- **`plater/fill_bed.rs`** holds the job:
  - selection system + plate selection via `PlateList::holding_plate`;
  - selected/unselected/locked polygons built with `arrange_job::polygon` and bed-exclusion
    nozzle-id helpers;
  - exclusion items from `arrange_job::exclusion_items` (1 bed with 1 mm gap in
    `params.excluded_regions`; 16 beds for `m_unselected`), bed shape from
    `arrange_job::params::arrange_config`;
  - area/capacity calculation, both the <=100 `arrangement::arrange` path and the >100 empty
    grid path, inflation/shrink updates, and apply/append finalization.
  - The placement kernel is the existing `arrangement` crate; no new packing code.
- **Project mutation:**
  - `Project::add_instance_copy(object, source, [instance_id, identify_id])` copies the
    source instance's transformation, printable, auto-drop, assemble frame and print-volume
    state under a fresh identity and appends its imported copy with the object's frame offset.
  - `Project::append_fill_object(source, identify_base)` appends an exact model clone with
    fresh object/volume/identify ids (same semantics as `Model::add_object`), and the session
    sets its name to `source_name + " " + itemid`.
  - Applied transforms use the arrange finalize convention: Z rotation and XY offset,
    preserving Z; the new/updated `(object_id, instance_id)` entries are registered with
    `notify_instance_update` and their `arrange_orders` recorded with the arrange item id.
- **`PlaterEdits`:** new objects are in `added_objects`; changed/new instances are covered by
  `transforms`, `instances` and the plate membership, so slicing and project export include
  them without extra export code.

## Included and deferred

- **Included:** copies and instances variants, the current plate selection, plate-local fixed
  geometry, exclusion areas, both packing paths, apply/rename/append semantics, return count,
  slice/export of the result.
- **Deferred:** web/wasm buttons and menu wiring, undo snapshots, progress/cancel callbacks,
  the prime-tower obstacle in fill-bed preparation, and the `CloneDialog` fill controls.

## Oracle and RED

- `crates/ares-cli/tests/orca_parity/plater_fill_bed.rs` uses a small 60 mm bed fixture
  derived from `orca_cli_ender3.3mf` so a 10 mm cube fills to a deterministic 16-instance
  grid (1 selected + 15 candidates with the automatic 1 mm spacing and 3.8 mm skirt/shrink
  margin). Both variants slice identically to Native slicing the exported project
  (`assert_plate_like_native`); copies also assert cloned names/ids and instances assert
  transform/bed membership. A second-plate instances case checks `select_plate_by_obj` and
  global stride restoration. Gates cover missing targets, non-printable selections and a full
  bed leaving the model unchanged.
- **RED** at the test commit: the new session methods do not exist yet, so both parity lanes
  fail to compile the test with missing `fill_bed_with_copies` / `fill_bed_with_instances`.
- **GREEN:** implement `plater/fill_bed.rs`, the project copy helpers, module exports and
  run both parity lanes plus workspace clippy, wasm32 `ares-core` check, fmt and diff check.
