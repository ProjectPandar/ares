# Plain 3MF plate data and CLI tower sizing

## Upstream boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:4699-4712`: the plater calls
  `PartPlateList::load_from_3mf_structure(plate_data_src)` only when
  `plate_data_src.size() > 0`; `plate_data_src` is cleared by every 3MF read and
  refilled from the last read's `<plate>` entries (`bbs_3mf.cpp:2415-2422`).
- `OrcaSlicer/src/slic3r/GUI/PartPlate.cpp:8545-8700`: `load_from_3mf_structure`
  creates one plate per `plate_data_src` entry. The `obj_to_instance_set`
  insertion loop at `:8562-8563` is commented out ("just test for file correct or
  not, we will rebuild later"); the function ends with `reload_all_objects()`
  (`:8690`, implementation `:7490-7537`).
- `reload_all_objects` clears all plate instance sets and puts each model
  instance on the first plate whose box intersects the instance's convex-hull
  bounding box, or on no plate if none intersects. One plate is no exception.
- `OrcaSlicer.cpp:4377-4382,4453`: the plates have the size of the saved bed at
  that point; an extent the project does not store is the current one.
  `translate_models` (`:4602-4698`) afterwards moves only the instances that are
  on a plate, so an instance outside every plate keeps its transform.
- `OrcaSlicer.cpp:1742-1760`: `LoadStrategy::LoadConfig` applies only while
  `.3mf && first_file`; later 3MF inputs load model geometry only. The embedded
  `Metadata/project_settings.config` (for example `wipe_tower_x = 165`) therefore
  stays from the first 3MF even when the last 3MF has no `<plate>` entries.
  `OrcaSlicer.cpp:6501-6509` then clamps that saved tower position into free space.
- `OrcaSlicer.cpp:5715-5812`: CLI arrange builds `plate_filament_counts` from
  `PartPlate::get_extruders_under_cli` (`PartPlate.cpp:3247-3430`) over that
  rebuilt membership, and the tower loop writes `wipe_tower_x/y` with
  `ConfigOptionFloats::set_at` for each valid plate that needs a tower
  (`:5791,5803`), growing the vectors to one entry per written plate.

## Rust boundary

- Destination: `crates/ares-core/src/project/domain/multipart/cli_stl.rs`
  (`Project::from_cli_models`), `crates/ares-core/src/project/load/archive.rs`,
  and `crates/ares-core/src/plater/arrange_job/wipe_tower.rs`
  (`PlaterSession::cli_plate_filament_counts`).
- Included: keep the last 3MF's plate count (default one when no plate data),
  initialize the plates, and rebuild the membership with the existing
  `reload_all_objects` port when the last 3MF carried plate data or the project
  is a merged saved project. `Project::cli_plate_data_src_present` is recorded
  from `!metadata.plates.is_empty()` in `archive.rs` and `load.rs`; it also gates
  the CLI tower counts. The first plain 3MF's embedded project settings and
  substitutions stay on the merged CLI project and enter `with_3mf_profiles`
  directly, so the saved tower position is fitted against the CLI presets.
- The rebuild runs on the saved bed before the bed-change translation, in
  `SavedCliBed::recenter` (presets given) and in
  `project_slice/state.rs::load_project_source` (no presets, no native preset
  refresh). The translation selects instances by object and instance id, because
  an instance without a plate record has no identify id.
- Deferred: `--export-3mf` of a sliced project with an instance outside every
  plate; the archive writer still refuses it. `Metadata/model_settings.config`
  object metadata feeds geometry and per-object settings, but not plate
  membership.
