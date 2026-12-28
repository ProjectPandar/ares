# STL `--no-check` Raw Validation Detail and Error Log

## Upstream Source Boundary
- `OrcaSlicer/src/OrcaSlicer.cpp:7015-7040`: log `got error when validate: <err.string>` to `00000.log` and write raw `err.string` (instead of `cli_errors[validate_error]`) into `result.json` whenever `no_check` is active prior to `--slice`, uniformly for 3MF and STL inputs and for `--slice` + `--export-3mf`.

## Ares Destination Boundary
- `crates/ares-cli/src/direct_stl/plates.rs`: thread `no_check` into `slice_failure` and apply `slicing::raw_validation_detail(&error, no_check)` on Linux before returning `CliFailure`.
- `crates/ares-cli/src/failure/plate.rs`: include validation error variants (`SliceError::Validate`, `FilamentsDifferentTemperature`, `SequentialPrintCollision`, `LayeredPrintCollision`) in `is_plate_error` so `PlateGate::fail` routes STL sliced-archive validation failures through `plate_failure`.
- `crates/ares-cli/src/export_3mf/stl.rs`: ensure `PlateGate::fail` logs `got error when validate:` and attaches `raw_validation_detail` on STL `--slice --export-3mf` validation refusals.

## Included Upstream Behavior
- `--no-check` before `--slice 0`, `--slice 1`, or `--slice 0 --export-3mf` on an STL input records raw `err.string` in `out/result.json` and logs `got error when validate: <err.string>` to `00000.log`.
- `--no-check` after `--slice` preserves the generic `cli_errors[validate_error]` message in `out/result.json`.

## Deferred Adjacent Behavior
- Short/empty STL `admesh` loader `00000.log` message (`deps_src/admesh/stlinit.cpp:63-70`).
