# Plain non-BBL selected plates without G-code

## Upstream behavior

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/OrcaSlicer.cpp:2042-2046` resets a positive `plate_to_slice` to 0 when
the loaded input is not a BBL-family 3MF, before plate validation at
`src/OrcaSlicer.cpp:5291-5299`. Negative selectors are not reset and still
fail with `CLI_INVALID_PARAMS` (−2); BBL-family selectors remain checked
against `partplate_list.get_plate_count()`.

The slice action at `src/OrcaSlicer.cpp:6441-6445` restores `plate_to_slice`
from the `slice` configuration and records `sliced_plate`, then
`src/OrcaSlicer.cpp:6522-6527` skips every plate whose one-based number
differs from the selector. A single-plate non-BBL input at selector 2
therefore slices no plate and exports no G-code. The run still reaches
`src/OrcaSlicer.cpp:8129-8137`, writing a success report with `plate_index`
equal to the requested selector, default `sliced_info` values, and no
`sliced_plates` entry.

## Rust boundary

For selector 0, `crates/ares-cli/src/slice_plates.rs` keeps its existing
all-plates route. On the positive-selector route,
`crates/ares-core/src/profiles/entry/cli_presets.rs:83-96` validates a
positive non-BBL selector as reset to 0 instead of rejecting it against the
loaded plate count; negative selectors remain invalid, and BBL-family
projects keep the plate-count range check.

Preset files still resolve and compose before plate selection. When the
selected positive plate is absent from a non-BBL project,
`crates/ares-cli/src/direct_project/replacement.rs` turns the core
`MissingProjectPlate` result into a report-only success instead of an error.
`crates/ares-cli/src/direct_project.rs` then skips G-code and statistics
writing, while `crates/ares-cli/src/result_json.rs` writes the success
report without a `sliced_plates` entry. Selector-1 slicing, selector-2
slicing of a BBL-family `two-plates.3mf`, and out-of-range BBL selectors
(`--slice 3`, report −2) stay unchanged.

## Checks

Use live Native and Ares slices with tracked Native-resaved 3MF inputs and
stock profile files from the pinned OrcaSlicer resources. Cover selector 2
on `export-stl-plain-raw/plain.3mf` with Creality and BBL stock presets
(report-only success, no G-code), the existing selector-2
`custom-gcode-overview/two-plates.3mf` control (plate 2 G-code), and
`--slice 3` on `two-plates.3mf` (invalid parameters). Compare exit status,
streams, output inventory, the Linux report with elapsed times normalized,
and ordered G-code with the generator line normalized, in both the official
and seeded profiles, plus every row of the selector census in both profiles.
