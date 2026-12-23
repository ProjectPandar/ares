# Non-BBL export settings, sliced G-code, and plate object IDs

## Owning upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `OrcaSlicer.cpp:1742-1758`: only the first positional `.3mf` loads the
  embedded configuration (`LoadModel | LoadConfig | AddDefaultInstances |
  LoadAuxiliary`); later files load models only.
- `OrcaSlicer.cpp:1759-1923`: configuration-derived names,
  `filament_count` (`:1893`), and preset-refresh setup run only inside the
  `if (is_bbl_3mf)` branch. For a 3MF whose root metadata is not
  Bambu/Orca family, that branch is skipped (`bbs_3mf.cpp:4160-4188`),
  so no retained printer/process/filament preset defaults are merged into
  the embedded raw config, and `filament_count` remains its CLI default 0
  (`OrcaSlicer.cpp:2528-2529`).
- `OrcaSlicer.cpp:3202-3205`: `different_settings_to_system` and
  `inherits_group` are resized to `filament_count + 2`; for non-BBL saved
  input this is two empty columns, not `embedded_filament_count + 2`.
- `OrcaSlicer.cpp:4250-4259` and `:6326-6332`: `--export-settings` writes
  the loaded `m_print_config` after applying `FullPrintConfig` defaults to
  the existing config keys. Keys absent from `m_print_config` and not
  members of `FullPrintConfig` (for example `bbl_use_printhost`,
  `default_bed_type`, `default_nozzle_volume_type`,
  `extruder_variant_list`, `host_type`, `plugins`, `printer_agent`,
  `thumbnails_format`, `upward_compatible_machine`) stay absent.
- `GCode.cpp:8338-8351`: the G-code config block serializes the applied
  full config from the same document raw settings; the plain `--slice`
  route therefore already emits the same reduced key set for non-BBL
  saved 3MFs.
- `OrcaSlicer.cpp:1768,1924-1926,5051-5066`: BBL first-file loading sets
  `need_arrange = false`; non-BBL first-file loading leaves/forces
  `need_arrange = true`; `--arrange 0` disables and `--arrange 1` forces.
- `OrcaSlicer.cpp:5619-5627`: when `need_arrange` runs, the arrange block
  default-constructs `Model original_model` before `Print::apply`.
  `Model` contains an `ObjectBase`-derived `ModelWipeTower` member
  (`Model.hpp:1704,1888`), so that construction consumes two ObjectBase
  IDs. `Print::apply` later allocates `PrintObject` IDs after those two
  IDs; `OrcaSlicer.cpp:8022` writes `obj->id().id` into
  `Metadata/plate_N.json` `bbox_objects[].id`. Thus a non-BBL saved project
  with default arrange (or any forced arrange) has plate object ID 39 for
  the stock control fixture, while BBL default (no arrange) or
  `--arrange 0` has 37.

## Ares destination

- The plain slice path resolves non-BBL saved projects from their sparse
  raw settings (no retained defaults) and calls
  `initialize_non_bbl_saved_cli_project_config()` (two preset columns,
  no default keys added). Export routes must use the same rule.
- `project_slice/validated.rs::slice_loaded_project_plate_with_archive`
  currently switches non-BBL (`system_catalog == None`) inputs to
  `ProjectInput::Bytes`, which takes the direct-project loader and the
  generic `initialize_cli_loaded_project_config` branch, retaining
  printer defaults and sizing groups from `filament_count`. Use
  `ProjectInput::SavedCliBytes` for this saved-CLI export route so it
  reaches the same sparse/non-BBL initialization as `--slice`.
- `CliPresetProject::export_settings_with_catalog` must resolve the
  non-BBL project from its sparse settings without retained defaults; the
  settings export initializer must call the non-BBL preset-group helper
  when the document is not BBL-family. Public `export_project_settings`
  uses the same non-retained loader.
- `project/export/sliced/object_ids.rs` receives the arrange-created
  `Model`/`ModelWipeTower` ID offset for saved CLI plate JSON: add 2 when
  the upstream arrange branch runs (`Disable` never; `Force` always;
  `Auto` only for non-BBL), applied to both single-plate and multi-plate
  `first_print_object_id` computations. `Metadata/plate_1.json` then
  carries Native's 39/37 IDs.

## Included and deferred

Included: complete byte/JSON/archive equality for non-BBL `--slice`,
`--export-settings`, and sliced/unsliced `--export-3mf` (G-code config
block, `settings.json`, `Metadata/project_settings.config`,
`Metadata/plate_1.json` object ID); arrange/non-arrange object-ID
witnesses; existing BBL export behavior remains unchanged.

Deferred: non-BBL multi-input 3MF export support (stays unsupported per
import-order slice), non-BBL other metadata differences not exercised by
the saved fixture, and GUI-only project save paths.
