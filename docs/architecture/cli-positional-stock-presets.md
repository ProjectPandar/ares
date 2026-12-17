# Stock preset sources for selected positional plates

## Upstream behavior

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`slice` selects the requested plate before model loading
(`src/OrcaSlicer.cpp:1573-1575`), and `Model::read_from_file` receives that
selector (`:1758`). `src/libslic3r/Format/bbs_3mf.cpp:2202-2221` assembles
only the objects belonging to that plate and skips the rest (`:2215-2221`).
For a BBL-family 3MF, the normative post-process check
(`src/OrcaSlicer.cpp:1800-1810`) also runs before any replacement preset is
read.

The CLI preset bundle is created lazily by `ensure_cli_preset_bundle`
(`:2083-2109`); `resolve_preset` invokes it for non-system presets
(`:2118-2158`, call at `:2131`). `load_config_file` (`:2205-2276`) parses
each `--load-settings`/`--load-filaments` document (`:2217`), returns
`CLI_CONFIG_FILE_ERROR` when parsing reports a reason (`:2218-2221`), when
an inherited preset cannot be resolved (`:2238-2241`), or when an exception
escapes (`:2271-2274`). The load-settings loop consumes those results at
`:2280-2287` and the load-filaments loop at `:2418-2428`. Inherited stock
presets resolve against the installed vendor bundles. An unresolved preset
prints `operator(): can not resolve preset %1%: %2%` (`:2238-2240`) and
returns `CLI_CONFIG_FILE_ERROR` (`src/libslic3r/Utils.hpp:47`, −5), whose
Linux report string is `"The input preset file is invalid and can not be
parsed."` (`src/OrcaSlicer.cpp:199`).

## Rust boundary

For selector 0, `crates/ares-cli/src/slice_plates.rs:66-73` computes
`preset_sources::sources_for_slice` whenever settings or filaments are
loaded. The selector > 0 route in
`crates/ares-cli/src/direct_project/replacement.rs:35-41` uses the same
unconditional source calculation, so a stock preset file's vendor path
registers its inherited stock parents without requiring `--datadir`. Vendor
discovery derives the vendor root from the selected preset path in
`crates/ares-cli/src/preset_sources.rs`; user preset document discovery
remains conditional on `--datadir` (`:213-217`).

Source calculation is only a classification pass over the supplied preset
documents. A document that cannot be parsed for inheritance classification
must not fail that pass: skip it in `preset_sources::load` (`:207-221`) and
let the ordered `--load-settings`/`--load-filaments` parser report the file.
That parser classifies malformed JSON as `SliceError::InvalidPresetFile`
(`crates/ares-core/src/profiles/load_settings.rs:119-125`), which maps to
`CliFailure::config_file_error` (`crates/ares-cli/src/failure/mapping.rs:383`)
and the Native exit 251 after the selected plate has been admitted.
Reporting a preset source-inventory failure with exit 1 before plate
admission and normative post-process validation does not match that order.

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
