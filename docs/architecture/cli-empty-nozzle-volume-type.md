# Empty `--nozzle-volume-type=` CLI Operand & Empty Flush-Matrix Vector Guard

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Config.cpp:1814-1821,1849-1854,1886-1898` (`DynamicConfig::read_cli`) and `OrcaSlicer/src/libslic3r/Config.hpp:2267-2289` (`ConfigOptionEnumsGeneric::deserialize`):
  - When `--nozzle-volume-type=` is supplied with an empty attached operand (`value.empty()`), `read_cli` treats the value as missing and consumes the next token (the input path or next option), causing `deserialize` to fail with `Invalid value for option --nozzle-volume-type`, `setup params error`, and exit code `254` (`CLI_INVALID_PARAMS = -2`, `OrcaSlicer.cpp:1329-1333`).
  - Passing an empty two-token `--nozzle-volume-type ""` clears the vector to empty and later triggers upstream OOB dereference (`OrcaSlicer.cpp:3977-3978`, `SIGSEGV`).
- `OrcaSlicer/src/libslic3r/OrcaSlicer.cpp:3951-3978` and `OrcaSlicer/src/libslic3r/PrintConfig.cpp:10832` (`PrintConfig::get_index_for_extruder`): flush-dataset lookup indexes per-nozzle `extruder_type` and `nozzle_volume_type` vectors; an empty vector must never panic in Rust.

## Ares Destination Boundary

- `crates/ares-cli/src/args/print_options/operands.rs`: reject an empty operand in `parse_nozzle_volume_type` so `--nozzle-volume-type=` exits `254` with `Invalid value for option --nozzle-volume-type` / `setup params error` (matching Native on both `--slice` and `--export-settings`, while avoiding downstream OOB/panic on `--nozzle-volume-type ""`).
- `crates/ares-core/src/options/flush_matrix/calculation.rs`: make `at` return `Option<&T>` (falling back to index `0` only when non-empty) so `dataset` and `minimum_volumes` never panic on an empty `nozzle_volume_type` or `extruder_type` vector.

## Included & Deferred Behavior

- **Included:** Reject empty `--nozzle-volume-type` operands at CLI parse (`rc=254`) across slice and export routes, and eliminate the `rc=101` index-out-of-bounds panic in `flush_matrix::calculation::at` when a project carries an empty vector.
- **Deferred:** General trailing-`=` next-token consumption (`Config.cpp:1849`) across unrelated CLI options; existing short-list rejection (`preparation.rs:57-65`) and valid two-token empty operands for other enum vectors (`empty_points_enum_vector_operands.rs`) remain unchanged.
