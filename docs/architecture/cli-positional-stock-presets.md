# Stock preset sources for selected positional plates

## Upstream behavior

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/OrcaSlicer.cpp:2083-2109` prepares the CLI preset bundle before
`src/OrcaSlicer.cpp:2205-2241` resolves `--load-settings` and
`--load-filaments` documents. Inherited stock presets resolve against the
installed vendor bundles. An unresolved preset prints
`operator(): can not resolve preset %1%: %2%` (`:2238-2240`) and returns
`CLI_CONFIG_FILE_ERROR` (`src/libslic3r/Utils.hpp:47`, −5), whose Linux
report string is `"The input preset file is invalid and can not be parsed."`
(`src/OrcaSlicer.cpp:199`).

## Rust boundary

For selector 0, `crates/ares-cli/src/slice_plates.rs:66-73` computes
`preset_sources::sources_for_slice` whenever settings or filaments are
loaded. The selector > 0 route in
`crates/ares-cli/src/direct_project/replacement.rs:35-46` currently computes
the sources only when `--datadir` is present, so a stock preset file's
vendor path never registers its inherited stock parents. Pass the source
bundle to `LoadSettingsSliceRequest` on the same terms as the selector 0
route. Vendor discovery already derives the vendor root from the selected
preset path (`crates/ares-cli/src/preset_sources.rs:220-248`); user preset
document discovery remains conditional on `--datadir` (`:213-217`).

Selector 0 and `--datadir` resolution stay unchanged. Positional plain-3MF
selector-2 skipping, model-load failure status on selector 0, multi-model
import and refresh semantics are outside this change.

## Checks

Use live Native and Ares slices with tracked Native-resaved 3MF inputs and
stock profile files from the pinned OrcaSlicer resources. Cover selector 1
with BBL and non-BBL vendors, the K3 exclusion conflict (exit 192, report
−64), selector 2 on `two-plates.3mf`, and controls for selector 0, a single
STL with stock presets, and a plain 3MF without presets. Compare exit status,
streams, output inventory, the Linux report with elapsed times normalized,
and ordered G-code with the generator line normalized, in both the official
and seeded profiles. Also compare every row of the accepted selector-1 and
selector-2 preset census in both profiles.
