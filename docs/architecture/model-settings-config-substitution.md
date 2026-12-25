# Model Settings and Layer Config Ranges Enum/Bool Substitution

## Scope

Source-cited slice of `OrcaSlicer@40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` covering forward-compatibility substitution and reporting during 3MF XML config deserialization.

### Upstream Boundary

All four 3MF XML config sites share one `ConfigSubstitutionContext(ForwardCompatibilitySubstitutionRule::Enable)` (`src/OrcaSlicer.cpp:1737`) passed into `ConfigBase::set_deserialize`:

1. `src/libslic3r/Format/bbs_3mf.cpp:2280` — object `<metadata>` via `ModelConfig::set_deserialize` (`src/libslic3r/PrintConfig.hpp:2645`).
2. `src/libslic3r/Format/bbs_3mf.cpp:5459` — part `<metadata>` via `ModelConfig::set_deserialize`.
3. `src/libslic3r/Format/bbs_3mf.cpp:5473` — dormant `precise_seam_config:*` `<metadata>` (applied only when `volume->is_precise_seam()`).
4. `src/libslic3r/Format/bbs_3mf.cpp:3099` — `Metadata/layer_config_ranges.xml` `<option>` via `DynamicPrintConfig::set_deserialize`.

Inside `ConfigBase::set_deserialize_raw` (`src/libslic3r/Config.cpp:668-709`):
- `coEnum`, `coEnums`, `coEnumsNullable`: tokens outside the option's enum type map replace the value with the option default (`nil` in non-nullable vectors still fails) and record a `ConfigSubstitution`.
- `coBool`, `coBools`, `coBoolsNullable`: non-`0`/`1` scalar tokens and enum-like vector tokens substitute via `enum_looks_like_true_value` / default bool value and record a `ConfigSubstitution`; non-enum tokens in bool vectors still fail.
- `Model::read_from_file` (`src/libslic3r/Model.cpp:515`) runs `sort_remove_duplicates` on `config_substitutions->substitutions` ordered by `(opt_key, old_value)` (`src/libslic3r/Config.hpp:2639-2645`), merging `project_settings.config`, `model_settings.config`, and `layer_config_ranges.xml` before CLI reporting (`src/OrcaSlicer.cpp:521-533,1992`).

### Ares Destination

- `crates/ares-core/src/options/json_deserialize/substitutions.rs` and `crates/ares-core/src/options/model_config_deserialize.rs`: shared `substitute_wire_value` helper for `Bool`/`Bools`/`BoolsNullable`/`Enum`/`Enums`/`EnumsNullable`, enabled on 3MF load (`Some(&mut substitutions)`) and disabled (`None`) for strict GUI/plater `Project::set_object_option` (`Tab.cpp`).
- `crates/ares-core/src/project/load/config_substitution.rs`: `ConfigSubstitution::sort_remove_duplicates` matching `(key, old_value)` ordering/dedup.
- `crates/ares-core/src/project/{model_settings.rs,model_settings/object_metadata.rs,model_settings/part_metadata.rs,layer_config_ranges.rs,load.rs,load/volume_metadata.rs,load/assemble.rs,load/assemble/volumes.rs}`: collect, merge, sort, and deduplicate substitutions across `project_settings.config`, matched objects/parts/dormant precise-seam metadata, and `layer_config_ranges.xml` (including `project_config_substitutions`).

### Deferred

- `--info` substitution warning wiring (`crates/ares-cli/src/cli_info.rs`) is tracked separately to avoid overlapping concurrent CLI `--info` work.
- ARD-0128 empty-numeric UB refusals and non-substitution malformed numeric / XML parse error codes remain unchanged.
- `project/domain/assembly/list/append.rs` assembly JSON `print_params` remains strict.
