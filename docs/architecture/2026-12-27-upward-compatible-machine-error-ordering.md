# `upward_compatible_machine` Reporting Order on `-2` and `-17` CLI Exits

## Upstream Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:2985-3005`: checks printer/process compatibility (`CLI_3MF_NEW_MACHINE_NOT_SUPPORTED` at `:2988`, `CLI_PROCESS_NOT_COMPATIBLE` at `:3000-3004`) and exits before line `:3005` assigns `sliced_info.upward_machines = upward_compatible_printers`. Consequently, `-17` (`ProcessNotCompatible`) and `-16` (`NewMachineNotSupported`) `result.json` reports omit `upward_compatible_machine`.
- `OrcaSlicer/src/OrcaSlicer.cpp:4945-4948`: checks `--repetitions > 1` with `--slice 0` (`CLI_INVALID_PARAMS` / `-2`) after line `:3005` has populated `sliced_info.upward_machines`, so `-2` `result.json` reports include `upward_compatible_machine` on both direct `--slice 0` and `--slice 0 --export-3mf`.

## Rust Destination

- `crates/ares-cli/src/dispatch.rs` (`run`): defer `--repetitions > 1` rejection on saved-3MF `--slice 0` past `dispatch::run` so preset/upward-machine loading runs first (`OrcaSlicer.cpp:3005` before `:4945-4948`).
- `crates/ares-cli/src/slice_plates.rs` (`run`) & `crates/ares-cli/src/slice_plates/admission.rs` (`plate_vendors`): compute `UpwardMachineInput` before `admission::plate_vendors` and attach the selected `upward_compatible_machine` list via `.with_upward_report(...)` when rejecting `--slice 0 --repetitions > 1`.
- `crates/ares-cli/src/export_3mf/saved.rs` (`export`):
  - Attach `std::mem::take(upward_report)` when `selection == 0` rejects `--repetitions > 1` via `repetitions::admit`.
  - Omit `upward_report` on pre-`:3005` compatibility failures (`SliceError::ProcessNotCompatible`, `SliceError::NewMachineNotSupported { .. }`, `SliceError::InvalidPrinterTechnology`) so `-17` on `--slice 0 --export-3mf` matches `OrcaSlicer.cpp:3000-3005`.

## Included Behavior

- Direct `--slice 0 --repetitions 2` (single-plate and multi-plate saved 3MF) emits `upward_compatible_machine` in `result.json` on exit `254` (`-2`).
- `--slice 0 --repetitions 2 --export-3mf` emits `upward_compatible_machine` in `result.json` on exit `254` (`-2`).
- `--load-settings <incompatible process> --slice 0 --export-3mf` omits `upward_compatible_machine` in `result.json` on exit `239` (`-17`), matching direct `--slice 0` and unsliced `--export-3mf`.

## Deferred Behavior

- Unifying `export_3mf/saved.rs` preset compatibility validation order with `slice_plates.rs` before `repetitions::admit` for simultaneous incompatible-process + `--repetitions > 1` remains outside this slice.
