# Direct STL settings export range validation

## Upstream owner

OrcaSlicer v2.5.0 validates the composed `m_print_config` before dispatching
CLI actions. `OrcaSlicer.cpp:4277–4283` calls `m_print_config.validate(true)`;
nonempty validity entries are printed, recorded as
`CLI_INVALID_VALUES_IN_3MF`, and returned through `flush_and_exit`.
`CLI_INVALID_VALUES_IN_3MF` is `-18` in `src/libslic3r/Utils.hpp:61`.
This validation precedes the action loop at `OrcaSlicer.cpp:6283`, including
`export_settings` at `:6326–6334` and `slice` at `:6441`.

## Ares boundary

Direct STL `--export-settings` enters
`crates/ares-cli/src/direct_stl.rs`, which calls
`ares_core::export_stl_settings` before returning the exported settings. The
core boundary is `crates/ares-core/src/profiles/entry/load_settings.rs`'s
`export_stl_settings` function. The slice path loads the same source and
validates it in `project_slice/state.rs:104–108` with the source's existing
`validate_print` value.

The export path must call `ProjectSettings::validate_loaded_config` with that
same source-owned `validate_print` value, after the profile has been loaded
and before export preparation. This keeps export and slice on the same
validation boundary without choosing a second policy at the export call site.

## Included behavior

- Apply the existing loaded-config validation to direct STL settings export.
- Preserve the source's `validate_print` value; do not replace it with a
  literal.
- Cover numeric range admission for `Ints`, `IntsNullable`, `Floats`, and a
  scalar `Int` through public CLI tests in both `--export-settings` and
  `--slice` modes.
- Preserve Native's invalid-values exit class (`-18`, observed as `238` by
  Unix shells) and the existing slice behavior.

## Deferred behavior

This slice does not alter the validation implementation in
`options/validation/loaded.rs`, including the subchecks after line 307 for
bridge flow, extruder clearance, and filament flow ratio. Their applicability
to direct STL processing remains controlled by the caller's existing
`validate_print` value. It also does not change range metadata, diagnostic
wording, settings serialization, 3MF export, or any other CLI action.

## Verification

Use synthetic machine, process, and filament presets plus a 20 mm cube. Run
Native and Ares independently in official and seeded environments. For each
included kind, compare export and slice exit behavior; retain the valid slice
controls and inspect the emitted settings only for the export success/failure
boundary. The nullable witness uses two filament slots so the composed value
is `215,nil`, matching Orca's range diagnostic.
