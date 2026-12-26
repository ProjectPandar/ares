# `model_settings.config` and `layer_config_ranges.xml` Parse Failure CLI Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Config.cpp:620-621` (`ConfigBase::set_deserialize`):
  - Throws `BadOptionValueException("Invalid value provided for parameter <opt_key_src>: <value_src>")` when deserializing an invalid option value in `Metadata/model_settings.config` or `Metadata/layer_config_ranges.xml`.
- `OrcaSlicer/src/libslic3r/Config.hpp:946, 1085, 1897, 2276-2282` (`ConfigOptionVector::deserialize` / `ConfigOptionEnumsGenericTempl<false>::deserialize`):
  - Throws `ConfigurationError("Deserializing nil into a non-nullable object")` when `"nil"` appears in a non-nullable vector option (such as `z_hop_types`).
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2280, 3087-3088, 3099` (`_BBS_3MF_Importer`):
  - `ptree::get<double>("<xmlattr>.min_z")` / `max_z` throws `conversion of data to type "double" failed` on non-numeric range bounds.
  - Exceptions propagate out of `Model::read_from_file` (`OrcaSlicer.cpp:1758, 1985`), where CLI exits with `CLI_FILE_CAN_NOT_READ` (`-6`, POSIX `250`), writes `result.json` (`return_code: -6`, `error_string: "The input model file to the slicer can not be parsed."`), and prints `<file>: <what>` to stderr across `--export-3mf`, `--slice`, and `--export-settings`.

## Rust Destination Boundary

- `crates/ares-core/src/slice_error.rs` & `crates/ares-core/src/slice_error/display.rs`: add `SliceError::ModelConfigParse(String)` carrying the exact upstream exception text.
- `crates/ares-core/src/options/model_config_deserialize.rs`: emit `SliceError::ModelConfigParse` for non-nullable vector `"nil"` and invalid option values on 3MF load (`substitutions.is_some()`), preserving `InvalidInput` for strict programmatic callers (`substitutions.is_none()`).
- `crates/ares-core/src/project/model_settings.rs` & `crates/ares-core/src/project/model_settings/part_metadata.rs`: decode XML wire structs first and convert via `from_wire` so `SliceError::ModelConfigParse` propagates intact without breaking XML syntax diagnostics (such as missing `@key`).
- `crates/ares-core/src/project/layer_config_ranges.rs`: propagate `SliceError::ModelConfigParse` from option decoding and emit `SliceError::ModelConfigParse("conversion of data to type \"double\" failed")` for unparseable `min_z`/`max_z`.
- `crates/ares-cli/src/{failure/report.rs, failure/export.rs, failure/mapping.rs, first_3mf/models.rs, settings_export.rs}`: route `SliceError::ModelConfigParse` (directly or inside `ModelRead`) to `CliFailure::invalid_model_input_detail` (`-6` / exit `250`, `result.json`, `<file>: <detail>`).

## Included and Deferred Behavior

- **Included**:
  - Invalid numeric/overflow option values and non-nullable vector `"nil"` in `Metadata/model_settings.config` (object and part overrides) and `Metadata/layer_config_ranges.xml`.
  - Non-numeric `min_z`/`max_z` range bounds in `Metadata/layer_config_ranges.xml`.
  - Consistent CLI `-6` (`250`) exit code, `result.json`, and stderr across `--export-3mf`, `--slice`, and `--export-settings`.
- **Deferred**:
  - Malformed XML syntax / missing attribute diagnostics outside `min_z`/`max_z` double parsing remain under existing `invalid project ... XML` diagnostics.
- **Compatibility Shells**:
  - `ModelSettingsWire` / `ObjectSettingsWire` / `PartSettingsWire` keep serde XML parsing separated from typed option decoding so XML structural errors stay unchanged while option parse failures return typed `SliceError::ModelConfigParse`.
