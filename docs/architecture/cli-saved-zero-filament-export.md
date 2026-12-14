# CLI export of a saved project with zero filaments

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `OrcaSlicer.cpp`.

- **Archive filament count:** the 3MF config is a bare `DynamicPrintConfig`
  (`:1736`). `Model::read_from_file` (`:1758`) fills it only with archive
  keys, so no definition defaults are present.
  `config.option<ConfigOptionStrings>("filament_settings_id")` without create
  (`:1823`) is null when the archive has no such key. `current_filaments_name`
  stays empty, and `filament_count = current_filaments_name.size()`
  (`:1893`) is 0. The definition default `{""}` (`PrintConfig.cpp:3635-3636`)
  does not take part.
- **No loaded filaments:** `filament_count` takes `load_filament_count` only
  when it is 0 (`:2528-2529`). With no `--load-filaments` both are 0, and the
  run continues.
- **Groups:** `inherits_group` and `different_settings_to_system` are
  resized to `filament_count + 2` (`:3202-3205`).
- **Filament keys:** `filament_settings_id` and `filament_ids` are written
  only inside the loop over loaded filaments (`:3593-3622`). With none
  loaded, `filament_ids` keeps the archive's value and `filament_settings_id`
  is not created.
- **Export:** `export_project` (`:8081-8082`, `:8393`) hands `m_print_config`
  to `_add_project_config_file_to_archive` (`Format/bbs_3mf.cpp:8199`)
  unchanged.

## Ares today

`Project::with_3mf_profiles` (`project/domain/profile_input/three_mf.rs`)
takes the archive count from the typed settings,
`project.settings().project.preset.filament_settings_id`. An absent key
resolves there to the definition default `[""]`, so a project saved with no
filaments counts as one. The overlay (`profile_input/overlay.rs`) then writes
`filament_settings_id [""]` and `filament_ids [""]`, and
`initialize_cli_loaded_project_config` sizes the groups to 3.

For the measured seed (Native `--arrange 0 --export-3mf` of
`tests/parity/export-stl-plain-raw/plain.3mf`), re-export with
`--export-3mf` differs from Native only in `Metadata/project_settings.config`,
in both lanes.

## Destination

- **`with_3mf_profiles`:** read the archive count from the raw
  `filament_settings_id`, decoded like the option (`decoded_vector_len`:
  absent = 0, a wire string is split as `set_deserialize` splits it), instead
  of the typed view.
- **Refusal:** `with_3mf_profiles` refuses a zero filament count ("project
  embeds no filament selection"). It no longer does so for a CLI load with no
  presets and no filaments: loaded names present, no machine or process
  loaded, and no selected filament. The count stays 0 there (`:2528-2529`).
  The plater route (no loaded names) keeps its selected count and its
  refusal.
- **Overlay:** for `filament_settings_id` and `filament_ids`, a key absent
  from the archive with a slot count of 0 stays absent.
- The groups need no change: `initialize_cli_loaded_project_config(0, …)`
  sizes them to 2.

## Included

- `--export-3mf` of a saved Bambu/Orca project whose config has no
  `filament_settings_id`, with no `--load-settings` and no
  `--load-filaments`.

## Deferred

- `--slice N` on a saved project whose selected plate lists no instance:
  Native exits with `-6` (the importer reads an empty model), Ares with `-50`.
  This is tracked separately and does not depend on the filament count.

## Witness

`export_3mf/saved_zero_filaments.rs`. Native generates the seed at test time
with `--arrange 0 --export-3mf` from
`tests/parity/export-stl-plain-raw/plain.3mf`. Native and Ares then re-export
it with `--export-3mf`, and `compare_archive_members` compares the full
archives. Both lanes.
