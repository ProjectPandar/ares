# Saved project selector zero strict and export statistics

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
reads the global `strict` option before the action loop at
`src/OrcaSlicer.cpp:1388-1397` and the `export_statistics` option at
`:1621-1622`. Neither depends on the plate selector.

For selector `0`, the action loop slices every plate. After slicing a
plate, `:7149-7166` records `slicing_warning_non_critical` entries in the
result report and, under `strict`, pushes the plate report and exits with
`CLI_SLICING_ERROR` (`-100`, POSIX `156`) before exporting that plate's
G-code. Without `strict`, the warning remains in the report and the run
continues. `:7181-7192` writes `plate_<n>.gcode` per physical plate when
`--outputdir` names a directory. `:7208-7216` writes the statistics
sidecar `plate_<n>.statistics.json` after G-code export when
`--export-statistics` is set and the output directory is non-empty; a
sidecar write failure records `CLI_EXPORT_STATISTICS_ERROR` (`-25`, POSIX
`231`) and keeps the G-code. The final report at `:8040-8136` records
`plate_index = 0`, `strict_mode`, both completed plate entries and their
warnings; without an output directory the per-plate G-code and statistics
files are omitted while `result.json` is still written.

## Ares boundary

`crates/ares-cli/src/direct_project/guards.rs` rejects `--strict` and
`--export-statistics` for a saved project with selector `0`.

Admit both flags on the all-plates route. Add `export_statistics` to
`PlateOptions` and write each plate's statistics sidecar from the
per-plate `GCodeProcessorResult` returned by the core batch slice, only
when an output directory is present. The core batch slice must record
moves when statistics are exported and return the completed processor
result to the completion callback. `result_json::write_plate_batch` must
record `strict_mode` from the arguments, and the existing per-plate
strict warning check must remain before G-code and statistics
publication. Sidecar write failures use the existing statistics failure
report.

## Acceptance and limits

Use Native-saved multi-plate and single-plate warning archives. Compare
Native and Ares exit status, empty stderr, filesystem inventory, complete
normalized `result.json`, G-code bytes, and complete statistics JSON apart
from the identifying `generator` string across `--strict`,
`--export-statistics`, both together, with and without `--outputdir`.

Included: selector `0` for saved projects with embedded presets, the
per-plate statistics sidecar and its write failure, strict warning failure
on any plate, and `strict_mode` in the success report.

Deferred: selector `0` with `--load-settings` or `--load-filaments`
replacement remains on its existing route; STL statistics and sidecar
paths for selector `1` are unchanged; exported sliced 3MF statistics
members are unchanged.
