# Non-Nullable `coEnums` `"nil"` Partial-Load Parity in Embedded Project Settings

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Config.hpp:2267-2289` (`ConfigOptionEnumsGenericTempl<false>::deserialize`): clears `values`, pushes each valid enum token in order, and throws `ConfigurationError("Deserializing nil into a non-nullable object")` when encountering `"nil"` (unless an earlier invalid enum token already returned `false` for substitution).
- `OrcaSlicer/src/libslic3r/Config.cpp:1165-1171` (`ConfigBase::load_from_json`): catches `std::exception`, leaves the already-loaded prefix in place (including the partially populated `coEnums` vector), and returns non-zero without emitting a `ConfigSubstitution`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2806-2810` (`_extract_project_config_from_archive`): records the error and continues loading with the partial config (`rc=0`).

## Rust Destination Boundary

- `crates/ares-core/src/options/json_deserialize/substitutions/interrupted.rs`: extend `interrupted_vector_value` to handle `OptionValueKind::Enums` when `"nil"` is encountered after zero or more valid enum tokens, retaining the decoded prefix and interrupting the embedded load at that key just like `Floats`, `Ints`, `Percents`, and `Bools`.

## Included and Deferred Behavior

- **Included**: embedded `Metadata/project_settings.config` non-nullable `coEnums` (`z_hop_types`) containing `["nil"]` and `["Normal Lift", "nil"]`, matching Native exit code, stderr, `result.json`, and full `--export-settings` output.
- **Deferred**: `Metadata/model_settings.config` `"nil"` in non-nullable `coEnums` throws out of `Model::read_from_file` (`rc=250/-6`) and is handled separately in the model-settings CLI failure slice.
