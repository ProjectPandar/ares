# Loaded-preset config substitution warnings in `result.json`

## Upstream boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:513-533` (`cli_record_warning`,
  `cli_report_config_substitutions`): prints each replaced option to `stderr`
  and appends a `{"class": "config_value_substituted", "file", "key",
  "old_value", "new_value"}` entry to `sliced_info.warnings`.
- `OrcaSlicer/src/OrcaSlicer.cpp:535-586` (`record_exit_reson`): writes
  `sliced_info.warnings` into the Linux-only `result.json` report on both
  success and failure exits.
- `OrcaSlicer/src/OrcaSlicer.cpp:1737-1758,1992`: collects and reports
  substitutions from loaded `.3mf` model inputs before `--load-settings` and
  `--load-filaments` are processed.
- `OrcaSlicer/src/OrcaSlicer.cpp:2205-2267,2280-2287,2420-2445`
  (`load_config_file`): loads each `--load-settings` and `--load-filaments`
  JSON file with `ConfigBase::load_from_json` and forwards non-empty
  substitutions to `cli_report_config_substitutions` using the CLI file
  argument string.
- `OrcaSlicer/src/libslic3r/Config.cpp:645-712`
  (`ConfigBase::set_deserialize_raw`) and `:866-1071`
  (`ConfigBase::load_from_json`): flattens JSON string arrays via
  `parse_str_arr` before deserialization, and substitutes unknown scalar or
  vector enum values (and bool wires) with the option default under
  `ForwardCompatibilitySubstitutionRule::Enable`.

## Ares destination boundary

- `crates/ares-cli/src/direct_stl.rs` and
  `crates/ares-cli/src/direct_stl/plates.rs`: forward accumulated
  `PositionalWarnings` to `result_json::write_plate_batch` for direct STL and
  multi-input `--slice` and `--export-settings` runs instead of passing an
  empty warning list.
- `crates/ares-cli/src/cli_info.rs`: record saved-project and loaded-preset
  substitutions into `PositionalWarnings` on standalone `--info` and emit them
  in `result.json`.
- `crates/ares-cli/src/export_stl.rs`,
  `crates/ares-cli/src/export_stl/validate.rs`,
  `crates/ares-cli/src/export_stl/routes.rs`,
  `crates/ares-cli/src/cli_actions.rs`, and `crates/ares-cli/src/main.rs`:
  thread `PositionalWarnings` through standalone `--export-stl` and
  `--export-stls` for saved projects and loaded presets without duplicating
  reports when combined with `--slice`.
- `crates/ares-cli/src/export_3mf.rs` and
  `crates/ares-cli/src/export_3mf/saved.rs`: record saved-project
  substitutions before `ExportPresets::load` on sliced 3MF export so project
  warnings precede loaded-preset warnings in `stderr` and `result.json`.
- `crates/ares-cli/src/preset_sources/export.rs`: emit preset substitution
  `stderr` lines only when `PresetReadContext::warnings` is `Some`, avoiding
  duplicate `stderr` output during secondary preset reads such as
  `--slice N --export-settings`.
- `crates/ares-cli/src/load_settings.rs`: report valid preset substitutions on
  the `ares slice --load-settings`/`--load-filaments` route.
- `crates/ares-core/src/options/json_deserialize/substitutions.rs`: decode
  string-array JSON values for scalar `OptionValueKind::Enum` and
  `OptionValueKind::Bool` before checking and substituting, matching
  `ConfigBase::load_from_json`.

## Included vs deferred behavior

- **Included**:
  - `config_value_substituted` entries in `result.json` (and matching `stderr`
    lines) for invalid enum values in process, filament, and machine presets
    (single and multiple substitutions, scalar, vector, and string-array-encoded
    scalar enums) and saved projects across direct `--slice`,
    `--export-settings`, `--export-3mf`, `--info`, and `--export-stl` routes,
    including `--strict` and combined saved-project plus loaded-preset inputs.
- **Deferred**:
  - Suppressing a preset file's substitution report when that same file fails
    `from` or `inherits` admission later in `load_config_file`
    (`OrcaSlicer.cpp:2225-2264`).
  - Reporting object- or part-level `Metadata/model_settings.config` enum
    substitutions from `Model::read_from_file`.
  - Double-reporting the first filament preset when `--load-defaultfila` loads
    it twice (`OrcaSlicer.cpp:2398,2427`).
