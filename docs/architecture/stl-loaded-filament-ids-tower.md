# STL `--load-filament-ids` prime tower and arrangement

Status: Accepted slice specification.

## Decision and upstream boundary

Upstream pin: OrcaSlicer v2.5.0-beta `345efec64`.

`OrcaSlicer.cpp:1674` declares the empty `used_filament_set`; it is filled only
at `OrcaSlicer.cpp:1936` from each positive `loaded_filament_ids` entry for a
non-BBL-3MF input, in the `else` branch of the BBL-3MF test at
`OrcaSlicer.cpp:1925-1937` (STL, OBJ, AMF, DRC and plain 3MF all count). The
CLI global arrange loop uses that set at `OrcaSlicer.cpp:5729-5812`:

- `from_project` is true when `used_filament_set` is empty. Then each plate's
  filament count comes from `PartPlate::get_extruders_under_cli(true, config)`
  and a tower is allowed only when `enable_prime_tower` is true and the print
  is not by-object (unless smooth timelapse needs it), with more than one
  filament or a smooth timelapse.
- When `used_filament_set` is non-empty (STL input with
  `--load-filament-ids`), every plate's filament count is
  `used_filament_set.size()` and the plate needs a tower whenever that count is
  positive.
- For a non-project input the loop creates `wt_x_opt` / `wt_y_opt` once
  before the plate loop from `WIPE_TOWER_DEFAULT_X_POS` /
  `WIPE_TOWER_DEFAULT_Y_POS` (165, 250), or `I3_WIPE_TOWER_DEFAULT_X_POS` /
  `I3_WIPE_TOWER_DEFAULT_Y_POS` (0, 250) on an I3 printer, clamped up to
  `WIPE_TOWER_MARGIN + tower_brim_width` (auto brim uses 8 mm). Inside the
  loop, only for `bedid < plate_count`, it writes the current `wt_x_opt` /
  `wt_y_opt` value to `wipe_tower_x` / `wipe_tower_y` for that plate, calls
  `PartPlate::estimate_wipe_tower_polygon` with the used filament count, writes
  the fitted position back into both `wt_x_opt` / `wt_y_opt` and the config,
  and adds the resulting tower polygon to the fixed arrange items. The next
  plate therefore starts from the fitted position of the previous plate, not
  from the default seed.
- `ArrangeJob` packs the objects around that fixed tower polygon, so the tower
  position and the object layout both follow the seed and used filament count.
- The CLI computes `flush_volumes_matrix` before the action loop
  (`OrcaSlicer.cpp:3851-4023`); `PartPlate::estimate_wipe_tower_footprint`
  reads it, so Type2 tower depth uses the computed matrix, not the default
  matrix left in the loaded project settings.
- A first positional `.3mf` with any `--load-filament-ids` or
  `--clone-objects` entries is rejected as `CLI_INVALID_PARAMS` before the
  file is read, whatever follows it (`OrcaSlicer.cpp:1742-1748`).
- A single AMF input uses the CLI arranger like OBJ and DRC. Non-BBL inputs
  are grounded with `ModelObject::ensure_on_bed` before arrangement
  (`OrcaSlicer.cpp:1978`, `Model.cpp:1896-1921`), including every AMF object.
- A 3MF loaded with `--slice N` keeps only objects on plate N that have
  volumes (`bbs_3mf.cpp:2202-2220, 2503-2515`). A plate number beyond the
  loaded plate count applies no filter. If the model is left with no objects,
  `Model::read_from_file` raises `"The supplied file couldn't be read because
  it's empty."` (`Model.cpp:500-501`) and the CLI exits with
  `CLI_DATA_FILE_ERROR` (250, or `CLI_FILELIST_INVALID_ORDER` afterwards only
  when an object survived for a non-first BBL 3MF).
- Before the global arrange loop starts, fresh positional models have not yet
  been added to the plate lists (`OrcaSlicer.cpp:5729-5812`); the tower
  estimate for a non-project CLI input therefore uses only the explicit
  `used_filament_set` count (filaments 1..=count) and no object-derived
  filaments. The slice-time fit (`OrcaSlicer.cpp:6480-6512`) runs after
  `rebuild_plates_after_arrangement`, so it sees the arranged plate objects.
- Every CLI model, plain-project and assembly arrange uses the prepared config
  from the flush-matrix preparation (`OrcaSlicer.cpp:3851-4023`, `:5619`), with
  or without `--load-filament-ids`; Native has one `m_print_config` changed by
  that preparation before arrange. Every CLI global arrange also uses the CLI
  tower loop (`OrcaSlicer.cpp:5729-5812`). When `used_filament_set` is empty
  (`from_project`), each plate's count comes from
  `PartPlate::get_extruders_under_cli` (`PartPlate.cpp:3247-3430`), which walks
  `obj_to_instance_set` filled from the loaded plate structure
  (`load_from_3mf_structure`). Fresh CLI STL, OBJ, AMF, DRC and plain 3MF inputs
  have no plate-structure membership before arrange, so every plate counts 0
  and no tower polygon is arranged; a saved project has membership and counts
  only the instances its plate structure assigned to each plate. The plain
  export loader captures the same preparation context from the embedded
  settings it has loaded.

Ares destination:

- `crates/ares-core/src/project/domain.rs` stores the CLI used-filament set on
  `Project`, populated from the positive CLI filament slot of every non-BBL-3MF
  input (STL, OBJ, AMF, DRC and plain 3MF) in
  `project/domain/multipart/cli_stl.rs` and
  `project/domain/profile_input/stl.rs`, and preserved by
  `project/domain/multipart.rs::copy_stl_model`.
- `crates/ares-core/src/plater/arrange_job.rs` sends every CLI global arrange
  through the CLI tower loop; GUI arrange keeps the `shown_towers` /
  `prepare_wipe_tower` path. The loop's own `updated` result decides whether
  tower positions are written back.
- `crates/ares-core/src/plater/arrange_job/wipe_tower.rs::cli_project_wipe_towers`
  implements the `used_filament_set` counts, tower eligibility, the per-plate
  seed write before `Towers::polygon` and the fitted position carried to the
  next plate. For `from_project`, only a saved project counts its plates'
  `plate_extruders` (loaded plate-structure membership); fresh non-saved inputs
  count 0 per plate. The initial seed reuses `tower_seed_position`.
- `crates/ares-core/src/plater/arrange_job/cli.rs` applies the tower positions
  only when the CLI loop produced them; no ids-specific writeback override.
- `crates/ares-core/src/plater/arrange_job.rs::prepared_full_config` builds the
  CLI arrange config from
  `project/effective_config/phases.rs::prepared_source` (the CLI flush-matrix
  preparation), and the profile-entry CLI arrange calls use it. The slice-time
  tower fit (`plater/slice_tower_fit.rs::fit_slice_wipe_tower`) applies the
  same prepared config so the fitted tower position follows the computed
  matrix too.
- `crates/ares-cli/src/direct_stl/inputs.rs` checks the first 3MF rejection
  before reading, and includes `CliModel::Amf` in the CLI-arranged model route.
- `crates/ares-core/src/project/load/archive.rs::read_cli_geometry` filters
  objects to the selected plate when `--slice N` is positive and within the
  loaded plate count, dropping objects without volumes, and returns the typed
  `SliceError::EmptySelectedPlate` when no object remains; `cli_stl.rs` passes
  the selection from `plain_3mf_selected`, and `direct_project.rs` checks the
  same rule before preset processing regardless of supplied preset files.
  `direct_stl/inputs.rs` maps the typed error to `CLI_DATA_FILE_ERROR` with
  the input path instead of matching error text.
- `crates/ares-core/src/project/domain/multipart/cli_stl.rs` grounds appended
  AMF objects through `ProjectObject::ensure_on_bed`.
- `crates/ares-core/src/plater/plate_list/wipe_tower.rs::Towers::footprint_from_count`
  and `polygon_from_count` size the fresh CLI arrange tower from the explicit
  count only; `arrange_job/wipe_tower.rs::cli_project_wipe_towers` uses them
  when `from_project` is false.
- `crates/ares-core/src/plater/arrange_job/cli.rs` accepts an optional
  `(PreparationContext, ConfigOverrides)` pair on every CLI arrange entry point
  (including `arrange_cli_project_plate` / `arrange_saved_plate`) and builds the
  single prepared config through `arrange_job.rs::prepared_full_config`
  (`slice_tower_fit.rs::prepared_tower_config`).
- `crates/ares-core/src/project/domain/assembly.rs` records positive
  `loaded_filament_ids` on the assembled project, and `amf/model.rs` gives AMF
  default instances label 0 so the single-input allocator assigns all object
  and volume IDs before default instances (`Model.cpp:331`), matching Native
  multi-object AMF labels.

## Included and deferred

Included: CLI global arrange for non-BBL-3MF inputs with
`--load-filament-ids`, including the used-filament tower size, per-plate seed
carry, fixed tower polygon and resulting arrangement; CLI flush-matrix
preparation before arrange for tower depth; first-3MF rejection with loaded
filament ids or clone counts; single-AMF CLI arrange; selected-plate object
filtering for non-BBL 3MF loads. Saved project CLI tower counting and positions
remain unchanged.

Deferred: GUI arrange behavior, object-assembly tower rules, D1
`filament_dev_*` config expansion, and any changes to the footprint estimator.
