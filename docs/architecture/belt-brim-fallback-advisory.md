# Validation warnings and the belt brim fallback advisory

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Print.cpp:1972–1986` (`Print::validate`) returns the
  blocking validation result separately from its ordered warnings.
- `src/libslic3r/Print.cpp:2169–2175,2187–2190` walks applied print
  objects for a belt printer. When a brim is requested and its type is
  Auto, Mouse ear or Painted, it adds this warning for the object:
  `Belt printers support outer and inner brim only. Auto, Mouse ear and Painted brim are printed as Outer brim only, using Brim width.`
  These types reach the warning when brim width, leading brim length, or
  extra brim width is positive. This predicate does not require a tilted
  belt or generated brim geometry.
- `src/OrcaSlicer.cpp:7008–7045` logs the warnings in order as
  `got warnings: <message>` at warning level only when validation
  returned no blocking error, before `Print::process`. The progress
  notification at `:7065–7074` does not populate the slicing-warning
  queue (`PrintBase.hpp:444–447`, `OrcaSlicer.cpp:456–471`). The JSON
  and strict handling at `:7143–7162` is for later slicing warnings,
  not these advisories.

## Rust destination

`crates/ares-core/src/print/validate.rs::validate_applied_project` returns
an ordered collection of validation messages on success; it retains the
existing `SliceError` on failure. Validation callers that only need the
verdict keep their current behavior. The first producer reads the
resolved object options and contributes one message per matching applied
print object, not per model record or generated brim. Do not substitute
`project_slice/belt/brim/mod.rs::enabled` for the request predicate:
that geometry helper adds tilt and purge exclusions. Keep the existing
fatal validation order and do not change brim geometry or defaults.

`project_slice/state.rs::apply_plate` carries the successful validation
result to the selected 3MF plate path in `project_slice/cli_plates.rs`,
where it can reach `crates/ares-cli/src/slice_plates.rs` before G-code
processing. Reuse `diagnostics.rs::DiagnosticLog::warning` for the
existing verbosity and logfile handling; core validation does not write
files. Keep these messages separate from `SlicedPlate.warnings`,
`result.json` and strict-mode decisions. Do not log them for a plate
whose validation fails.

This slice includes the selected saved-project CLI path. Other warning
producers (tilt, brim-object gap, Arrange and the fixed-bed note), GUI
object links, and replay of Native's all-plate precheck messages are
outside this slice.

## Public CLI parity

Use a synthetic, single-object saved belt plate. Exercise Auto, Mouse ear
and Painted requests on the resolved IdeaFormer IR3 V2 profile or an
equivalent clean belt fixture with no unrelated diagnostic lines. Both
Native modes must supply the expected diagnostic bytes at run time.

- At `--debug 2 --logfile logs/diagnostics.log`, require the exact
  `got warnings: ` line once for each fallback type, and compare the
  diagnostic file byte-for-byte through the same CLI artifact boundary
  as `crates/ares-cli/tests/orca_parity/cli_debug_logfile.rs`. Ordinary
  outer brim and zero-size fallback requests must not log the advisory.
  Do not add normalization for unrelated diagnostic text.
- Below warning verbosity, an otherwise successful fallback request
  must not log the advisory. With no logging flags, a successful
  fallback request must leave `result.json` and the complete ordered
  G-code unchanged relative to the same input with logging enabled.
  Compare the complete artifacts using the existing wall-clock and
  generator-header comparison rules where applicable; do not add new
  exclusions. The advisory must not enter either JSON warning field or
  affect the exit status or G-code publication.
