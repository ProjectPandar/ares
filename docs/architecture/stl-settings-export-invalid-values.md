# Invalid-values exit for direct STL settings export

This slice is stacked on the accepted, unmerged STL settings-export range
validation predecessor `d3c79cda8c`. That change adds validation before export
preparation; it leaves the CLI error mapping unchanged.

## Upstream boundary

In OrcaSlicer v2.5.0, `OrcaSlicer.cpp:4277–4284` calls
`m_print_config.validate(true)`. When validation returns errors, the CLI prints
the invalid values, calls `record_exit_reson` with
`CLI_INVALID_VALUES_IN_3MF`, and calls `flush_and_exit` with the same code.
`src/libslic3r/Utils.hpp:61` defines that code as `-18`. This happens before
CLI action dispatch, so the `export_settings` action at
`OrcaSlicer.cpp:6326–6334` does not write the requested settings file.

## Rust destination

For standalone direct STL `--export-settings <file>` with explicit loaded
presets, `crates/ares-cli/src/direct_stl.rs:241–253` currently converts the
`SliceError::InvalidValuesInProject` from `export_stl_settings` into a generic
I/O error. Preserve that typed validation failure at this boundary and reuse
its `-18` classification and failure reporting from
`crates/ares-cli/src/failure/mapping.rs:138–150`. Leave settings validation in
the core export function and leave other error mappings unchanged.

## Observable behavior

On Linux, given a loaded preset with an out-of-range value:

- The process exits with status `238`.
- `result.json` contains `return_code: -18` and
  `error_string: "Invalid parameter value(s) included in the 3mf file."`.
- The requested settings file is not written.

Compare these observables against live Native in both official and seeded
parity runs. Use a synthetic STL and loaded presets with
`initial_layer_fan_speed: ["150"]`; the valid control changes only that value
to `["40"]` and must still exit `0`, write the settings file, and report
`return_code: 0`. Stderr is not compared.

## Deferred

Other validation exits, the 3MF input and export paths, stdout export, and
combined export/slice ordering are outside this slice.
