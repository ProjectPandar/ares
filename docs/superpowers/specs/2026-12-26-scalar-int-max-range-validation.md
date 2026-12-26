# Scalar `coInt` `INT_MAX` Range Validation Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Config.hpp:1040-1052` (`ConfigOptionInt`): scalar integer option has no `nil_value()` sentinel and serializes `INT_MAX` (`2147483647`) as `"2147483647"`.
- `OrcaSlicer/src/libslic3r/Config.hpp:1083,1140-1147` (`ConfigOptionIntsTempl<false>`): only non-nullable vector `coInts` reserves `INT_MAX` as its `nil_value()` sentinel and throws `ConfigurationError("Serializing NaN")` when serializing it.
- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:12642-12662` (`Slic3r::validate`): formats out-of-range scalar `coInt` values (`wall_loops = 2147483647`) as `wall_loops: 2147483647 not in range [0, 1000]`, exiting `238` (`-18`, `CLI_INVALID_VALUES_IN_3MF`) on embedded project settings and `254` (`-2`, `CLI_INVALID_PARAMS`) on CLI options.

## Rust Destination Boundary

- `crates/ares-core/src/options/validation/loaded.rs`: restrict the `nil_sentinel_serialization_error` branch in `collect_range_errors` to `OptionValueKind::Ints` (vector), leaving scalar `OptionValueKind::Int` to report the upstream range-validation diagnostic.
- `crates/ares-core/src/project/settings_export.rs`: restrict the export sentinel check to `OptionValueKind::Ints`, matching `ConfigOptionInt::serialize()`.

## Included and Deferred Behavior

- **Included**: scalar `coInt` `2147483647` (`INT_MAX`) validation in both embedded `project_settings.config` (`--export-settings`) and CLI flags (`--wall-loops 2147483647`), matching Native exit code, stderr, and `result.json`.
- **Deferred**: non-nullable vector `coInts` `INT_MAX` refusal remains governed by `docs/architecture/ard-0128-numeric-vector-element-refusal.md`.
