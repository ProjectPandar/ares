# CLI `--assemble --export-3mf` loaded-settings validation

## Upstream source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`):

- `src/OrcaSlicer.cpp:7075-7109`: `Print::validate` failures map to
  `CLI_VALIDATE_ERROR` (`Utils.hpp:72`, exit code 238 on Unix) and stop
  before writing an output archive; `no_check` records the same failure.
- `src/OrcaSlicer.cpp:4974-4999,7406-7471`: the assemble/export route runs
  validation on the loaded project settings before packaging unsliced
  output or refusing a multi-object/multi-plate assemble without
  `--arrange 1`.

## Ares destination boundary

- `project/export/assemble.rs::export_cli_assemble_3mf` validates loaded
  settings before the multi-object/multi-plate refusal;
  `export_assembled_project_3mf` validates before unsliced packaging.
- `crates/ares-cli/src/export_3mf/assemble.rs` maps
  `SliceError::InvalidValuesInProject` through
  `failure::slice_error_to_failure`, producing exit 238 and the native
  stderr message.

## Included and deferred

Included: invalid saved settings under `--assemble --export-3mf` (with or
without `--arrange 1`) exit 238 with native stderr and no output archive.
Deferred: none.
