# CLI `--info` Config Substitution Warnings Across All Sources

## Scope

Source-cited rewrite slice of `OrcaSlicer@40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` aligning `--info` (standalone and combined with export/slice actions) with upstream config substitution reporting across all positional 3MF inputs and preset files.

### Upstream Boundary

1. **Positional 3MF load loop (`src/OrcaSlicer.cpp:1724-1998`)**:
   - Every positional input file in `m_input_files` is loaded in argument order (`:1724-1997`).
   - `Model::read_from_file` (`src/libslic3r/Model.cpp:515`) sorts and deduplicates `config_substitutions->substitutions` across `Metadata/project_settings.config`, `Metadata/model_settings.config`, and `Metadata/layer_config_ranges.xml` by `(opt_key, old_value)` (`src/libslic3r/Config.hpp:2639-2645`).
   - `cli_report_config_substitutions(file, config_substitutions.substitutions, sliced_info)` (`src/OrcaSlicer.cpp:520-534,1992`) emits each positional file's substitutions once to stderr and appends them to `sliced_info.warnings` for `result.json`, before any presets or actions run.
2. **Unmatched `layer_config_ranges.xml` ordinals (`src/libslic3r/Format/bbs_3mf.cpp:2235-2238,3053-3108`)**:
   - `_extract_layer_config_ranges_from_archive` (`:3053-3108`) parses every `<object id="N">` (`N > 0`), running `config.set_deserialize(opt_key, value, config_substitutions)` (`:3099`) into `m_layer_config_ranges[N]`.
   - Object association (`:2235-2238`) looks up `object.second + 1` in `m_layer_config_ranges` and silently ignores ordinals beyond the model's object count without failing the load.
3. **Per-file preset load loop (`src/OrcaSlicer.cpp:2204-2276,2280-2458`)**:
   - For each file in `--load-settings` and then `--load-filaments`, `load_config_file` opens and parses the file (`:2206-2231`), calls `resolve_preset` (`:2238`), validates `config_type` (`:2243-2259`), and only then calls `cli_report_config_substitutions(file, config_substitutions, sliced_info)` (`:2263`).
   - If a later preset file fails `resolve_preset` (`CLI_CONFIG_FILE_ERROR` / exit `251`), earlier files retain their reported warnings while the failing file emits none.
4. **Action loop (`src/OrcaSlicer.cpp:6330-6340`)**:
   - `--info` runs inside the action loop after all positional and preset load warnings have already been emitted once, so combining `--info` with `--export-3mf`, `--export-settings`, `--export-stl`, `--export-stls`, or `--slice` never duplicates warnings and preserves `sliced_info.warnings` in `result.json`.

### Ares Destination Boundaries

- `crates/ares-core/src/project/layer_config_ranges.rs`: parse `object.ranges` (recording substitutions) for every positive unique ordinal and only attach to `objects[ordinal - 1]` when `ordinal <= objects.len()`.
- `crates/ares-core/src/project/load/archive.rs` & `crates/ares-core/src/project/domain/multipart/cli_stl.rs`: retain `config_substitutions` on `Project` returned by `read_cli_geometry` (`request.is_none()`) and expose `CliModel::substitutions()`.
- `crates/ares-cli/src/first_3mf.rs` & `crates/ares-cli/src/cli_info.rs`: emit positional 3MF substitution warnings in input order `0..N` via `Admission::record_warnings`, then seal `PositionalWarnings` after `print_info_only` so subsequent combined actions do not duplicate stderr or `result.json` warnings.
- `crates/ares-cli/src/positional_warnings.rs`, `crates/ares-cli/src/export_stl.rs`, `crates/ares-cli/src/export_stl/{routes.rs,validate.rs}`, `crates/ares-cli/src/cli_actions.rs`: thread `PositionalWarnings` through STL export routes so `result.json` writes `warnings.take()` instead of `&[]` and preset warnings respect sealing.
- `crates/ares-cli/src/preset_sources/{mod.rs,export.rs,resolve.rs}`: resolve each preset file (`load_file` + `config_type`) before emitting its substitution warnings in loop order (`OrcaSlicer.cpp:2238-2263`).

### Deferred

- `--info <stl> <saved.3mf>` positional ordering exit code (`252` vs `250`) is unrelated to substitution warnings and deferred.
- Foreign-3MF `--assemble` / `--orient` / `--export-3mf` routes remain out of scope.
- Native v2.5.0 segfaults on STL + minimal `User` preset JSON lacking `inherits` and full machine defaults; STL + `--load-settings --info` parity tests use valid inherited presets where Native exits `0`.
