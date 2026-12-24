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
  bounding box, or on no plate if none intersects.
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
  initialize the plates, and call `reload_slice_plate_membership` (the existing
  `reload_all_objects` port) after the printer settings are resolved, in
  `with_3mf_profiles` / `with_stl_profiles`, when `plate_data_src` is present;
  record `Project::cli_plate_data_src_present` from
  `!metadata.plates.is_empty()` in `archive.rs` and `load.rs`, and gate the CLI
  tower counts on that field.
- Deferred: saved-project plate reload and BBL 3MF project handling keep their
  existing paths; `Metadata/model_settings.config` object metadata still feeds
  geometry and per-object settings, but not plate membership.
