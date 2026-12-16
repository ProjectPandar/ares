# Saved export triangle limit

`--mtcpp <n>` with `--export-3mf` applies the per-plate triangle limit to
a saved 3MF project for both selected (`--slice N`) and all-plate
(`--slice 0`) exports. Omission and zero disable the limit, equality
passes, and a limit after `--slice` does not apply. Reuse the counting rule
and ordered flag handling described in
[Direct STL plate triangle limit](cli-mtcpp.md) and the saved selected
route in [Saved selected-plate triangle limit](cli-saved-selected-mtcpp.md).

## Source boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/PrintConfig.cpp:12809–12814` declares `mtcpp` as a CLI
  integer option. `src/OrcaSlicer.cpp:6289,6394–6395` starts with no limit
  and reads the option in action order.
- `src/libslic3r/Format/bbs_3mf.cpp:4629–4634,4953–4969,4986–5004`
  restores plate membership and shared model instances. Multiple
  instances of one mesh each contribute their facets to the plate total.
- `src/OrcaSlicer.cpp:6441–6445,6485,6524,6555–6579,6610–6641` runs the
  selected-plate or all-plates preflight before slicing or exporting.
  `:6631–6642` sums the facets and rejects the first plate strictly above
  a nonzero limit. `:6639` writes
  `plate <index>: triangle count <count> exceeds the limit:<limit>` to the
  file sink, `:6640` records `CLI_TRIANGLE_COUNT_EXCEEDS_LIMIT` with the
  failing one-based plate, and `:6641` exits before G-code or 3MF export.
- `src/OrcaSlicer.cpp:229` and `src/libslic3r/Utils.hpp:80` select the
  failure message and `-59` family (process status 197). The report at
  `:535–586` has no `sliced_plates`. For a selected export the failed
  plate has zeroed layer height, wall loops, and sparse infill density.
  For an all-plates export, a later failing plate retains the settings
  recorded by the preceding plate's preflight; a first-plate failure has
  zeros. Successful exports (`:7047–7055,7174,7181–7193,7259–7275`)
  report the requested `plate_index` and per-plate triangle counts.

## Rust destination

`ares-cli/src/export_3mf/saved.rs` builds the shared `SlicerContext` for
the saved export route and must pass the ordered `args.mtcpp` through
`SlicerContext::with_max_triangle_count`. Existing forwarding in
`project_slice/archive_plate.rs` gives the limit to both the single-plate
and all-plates slicing paths.

The all-plates core path in
`ares-core/src/project_slice/cli_plates/archive.rs` must retain the failing
plate and the last recorded plate report, returning `CliPlateFailure`
instead of discarding them. `export_with_report` and `export_selection`
propagate that carrier to `ares-cli/src/export_3mf/saved.rs`. The CLI then
uses the existing `failure::slicing::{selected_failure,all_plates_failure}`,
`project_slice_error`, and `with_plate_batch` reporting so the log line,
report fields, no-publish behavior, and `-59` status match Native. The
single-plate selected route keeps its `selected_failure` handling.

Keep omitted/zero limits, limits after `--slice`, direct STL, loaded
preset replacement, `--outputdir` cases outside this slice, and other
import formats unchanged. Do not alter `ROOT` parity tests.

## Verification

Native-resave a two-plate project with a 12-facet cube on plate 1 and two
instances of that 12-facet cube on plate 2, plus the stock 696-facet MK4
fixture. Compare both CLIs in both reference modes with `--export-3mf`:

- limits 23 (all plates), 12 (selected plate 2), and 11 (selected plate
  1), plus 1 on the single-plate MK4 fixture, reject with status 197,
  empty stderr, the exact triangle log line and report, no `exported.3mf`,
  and no `sliced_plates` entry;
- a limit equal to a plate's count and a zero limit export the expected
  archive and report for selected and all-plates requests;
- a limit after `--slice` and an omitted limit do not reject;
- `--debug 0` suppresses the triangle diagnostic while preserving the
  refusal, and normalized archives match on success.
