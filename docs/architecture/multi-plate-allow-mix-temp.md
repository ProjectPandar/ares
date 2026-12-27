# Multi-Plate `--allow-mix-temp` Validation Parity

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:1617-1619` (`CLI::run`):
  - Reads the `--allow-mix-temp` CLI boolean option into `allow_mix_temp`.
- `OrcaSlicer/src/OrcaSlicer.cpp:7008-7009` (`CLI::run` per-plate slicing loop):
  - Calls `print_fff->set_check_multi_filaments_compatibility(!allow_mix_temp);` before `print->validate(&warnings)` for every plate iterated by both `--slice 0` (all plates) and `--slice N` (single plate).

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/cli_plates.rs` (`prepare_plates`):
  - Forward `allow_mix_temp: context.allow_mix_temp()` in the `state::PlateValidation` struct passed to `state::apply_plate` so multi-plate `--slice 0` applies the same temperature-compatibility gate as single-plate slicing.

## Included and Deferred Behavior

- **Included**: Forwarding `context.allow_mix_temp()` in `cli_plates::prepare_plates` for multi-plate CLI slicing (`--slice 0`), matching `OrcaSlicer.cpp:7008`.
- **Deferred**: Single-plate `--slice N` and direct STL routes already forward `allow_mix_temp` and remain unchanged.
