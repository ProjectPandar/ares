# Zero bed temperature on non-Bambu printers

## Source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`),
`src/libslic3r/Print.cpp:2841-2874`: a zero entry in the selected bed type's
temperature vector marks the plate type unsupported on Bambu Lab printers,
but on other printers a zero bed temperature can mean an unheated bed. Commit
`43c34c8c` (v2.5.5 #18109) keeps the error only for Bambu Lab printers; on
other printers with `support_multi_bed_types` it adds a warning and continues.

## Rust boundary

`crates/ares-core/src/print/validate/bed_filament.rs`: for each used filament
with a zero bed temperature, return the validation error when `bbl` is true;
otherwise return a `ValidationWarning::from_check` with the same
`Plate N: <bed> does not support filament M` text. Callers append warnings
and keep slicing (`validate.rs` `validate_applied_project` and the flat
`validate_print` path).

## Verification

`crates/ares-cli/tests/orca_parity/cli_bed_filament.rs`: BBL controls keep the
195/-61 rejection; the Ender-5 Max (non-BBL, `support_multi_bed_types=1`)
project with a zero plate temperature exits 0 and matches the v2.5.5 report.
