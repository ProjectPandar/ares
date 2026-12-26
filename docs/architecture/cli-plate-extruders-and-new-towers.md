# CLI Plate Extruders & GUI-Only New-Plate Towers (`PartPlate.cpp:3247-3417,6635-6640`)

## 1. `PartPlate::get_extruders_under_cli` (`PartPlate.cpp:3247-3417`)

### Upstream Source Boundary
- `OrcaSlicer/src/slic3r/GUI/PartPlate.cpp:3076-3245` (`PartPlate::get_extruders`): iterates `m_model->objects` and requires `contain_any_instance_totally(obj_idx)` without checking `instance->printable`. Used by GUI workflows (`ArrangeJob.cpp:501`, `Plater.cpp:23279-23296`, `GUI_Factories.cpp:1203-1216`) and explicitly by `PartPlate::estimate_wipe_tower_footprint` (`PartPlate.cpp:3980`, even when invoked from CLI).
- `OrcaSlicer/src/slic3r/GUI/PartPlate.cpp:3247-3417` (`PartPlate::get_extruders_under_cli`): iterates `obj_to_instance_set`, validates `(obj_id, instance_id)` via `valid_instance`, and skips `!instance->printable` (`:3266-3277`). It counts printable instances on the plate even when partially or wholly outside bed bounds, and excludes unprintable instances.
- CLI call sites in `OrcaSlicer/src/OrcaSlicer.cpp`:
  - `:4565` (CLI recenter tower bounds) + `:4586` (`estimate_wipe_tower_footprint(print_config, filaments_cnt)`).
  - `:5736` (CLI global arrange `from_project` filament counts).
  - `:5879` (CLI single-plate arrange `saved_plate_tower` filament count).

### Ares Destination Boundary
- `crates/ares-core/src/plater/plate_list/extruders.rs`: keep `PlateList::plate_extruders` matching `PartPlate::get_extruders` for GUI callers (`arrange_job/wipe_tower.rs:310`, `plate_grouping.rs:91`, `flush_options.rs:41`) and `Towers::footprint` (`plate_list/wipe_tower.rs:78`, matching `PartPlate.cpp:3980`). Add `PlateList::plate_extruders_under_cli` sharing the per-object/custom-gcode/mixed-slot collection helper and iterating `self.plates[index].instances` with `valid_instance` + `instance.printable()`.
- Switch the three CLI tower/recenter callers to `plate_extruders_under_cli`:
  - `crates/ares-core/src/plater/slice_tower_fit.rs` (`merge_cli_tower_bounds`, also using `towers.footprint(index, extruders.len(), false)` per `OrcaSlicer.cpp:4586`).
  - `crates/ares-core/src/plater/arrange_job/wipe_tower.rs` (`cli_plate_filament_counts`).
  - `crates/ares-core/src/plater/arrange_job/cli/saved_plate.rs` (`saved_plate_tower`).
- Adjacent CLI callers (`OrcaSlicer.cpp:6676,6713`, TPU and mixed-filament slice admission outside `plater/`) are out of scope for this slice.

## 2. GUI-Only New-Plate Tower Positioning (`PartPlate.cpp:6635-6640`)

### Upstream Source Boundary
- `OrcaSlicer/src/slic3r/GUI/PartPlate.cpp:6635-6640` (`PartPlateList::create_plate`): calls `set_default_wipe_tower_pos_for_plate(new_index, true)` only inside `if (m_plater)` (GUI mode).
- Under CLI (`m_plater == nullptr`), `OrcaSlicer.cpp:5799-5805` writes `wipe_tower_x`/`wipe_tower_y` only for pre-arrange `bedid < plate_count`; overflow plates created during arrange finalization never append new entries and reuse index `0` via `get_at`.

### Ares Destination Boundary
- `crates/ares-core/src/plater/arrange_job.rs`: gate both `place_new_towers` and its `check_positions_for_new_plate` pre-check on `matches!(origin, ArrangeOrigin::Gui)` instead of `!cli_project`, and remove the redundant `cli_project` flag.
- GUI paths (`ArrangeOrigin::Gui` in `arrange_job.rs` and `PlaterSession::add_plate` in `plater/session/plates.rs`) stay unchanged.
