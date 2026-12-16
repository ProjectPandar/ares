# `--no-check` validation detail

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) validates each plate in `src/OrcaSlicer.cpp:7009-7042`. The error branch writes the validator text to the error log and stderr at `OrcaSlicer.cpp:7015-7016`.

For the Linux report, `OrcaSlicer.cpp:7036-7039` selects the recorded `error_string`:

- when `no_check` is active, `record_exit_reson` receives the raw `err.string`;
- otherwise it receives the generic `cli_errors[validate_error]`.

The raw text applies to all validation exit families: `-51` generic validation and `-61` filament/plate incompatibility (`SliceError::Validate`), `-62` incompatible temperatures (`SliceError::FilamentsDifferentTemperature`), `-63` sequential collision (`SliceError::SequentialPrintCollision`), and `-64` layered collision (`SliceError::LayeredPrintCollision`). The message bytes are preserved verbatim, including embedded or trailing line feeds. This report choice applies to selected-plate slicing, all-plates slicing, and sliced archive export; stderr and validation log records are unchanged. Existing CLI argument-order handling decides whether `no_check` is active.

## Rust boundary

- `crates/ares-cli/src/failure/slicing.rs` extracts the raw `message` for all four validation variants when `no_check` is active and returns no detail otherwise.
- The helper is reused by `failure/slicing.rs::selected_failure` for the selected-plate and sliced-archive routes and by the all-plates failure construction in `slice_plates.rs` through a helper in `failure/slicing.rs`.
- `CliFailure::with_validation_detail` in `failure/report.rs` writes the extracted detail to the Linux report `error_string`. Return codes, stderr mapping and log output remain unchanged.

## Included and deferred

Included: raw `--no-check` report `error_string` detail for the four validation variants on selected, all-plates, and sliced-archive routes; five validation exit families and selected width/bed controls; the sequential sliced-archive case.

Deferred: validation messages and predicates; generic non-`no-check` report text; `--no-check` argument-order semantics; non-validation failures; other report fields.

## Verification

Compare Native and Ares on Native-resaved projects with `--no-check` before `--slice` for bridge width (`-51`), bed compatibility (`-61`), incompatible temperatures (`-62`), sequential clearance (`-63`), and bed exclusion (`-64`). Cover one selected and one all-plates case per family, with selected width and bed as controls, plus a selected sliced-archive sequential case. Compare exit code, stdout, stderr bytes, validation log bytes, full report JSON, and working-directory inventory in both modes.
