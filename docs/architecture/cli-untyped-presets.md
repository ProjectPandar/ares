# Presets without a `type` on the command line

## Scope

Resolve the preset type of a `--load-settings` or `--load-filaments` file that
has no `type` key. The OrcaSlicer GUI never
writes that key, so every preset saved from the GUI is such a file.

## Upstream contract (v2.5.0)

- `Config.cpp:1557-1563` (`ConfigBase::save_to_json`) records only `version`,
  `name` and `from` next to the options.
- `OrcaSlicer.cpp:2233-2241` (`load_config_file`) probes the type when the key
  is missing and keeps an explicit value otherwise.
- `OrcaSlicer.cpp:2109-2152` (`resolve_preset`) returns early only for a typed
  file without a parent. A file without a type always goes through the loaded
  collections: the vendor manifest tree for `from: system`, the data directory
  for user presets. A preset without a parent is therefore replaced by its
  complete collection config.
- `PresetBundle.cpp:689-722` (`resolve_preset_config_type`) tries the printer,
  process and filament collections in this order (`PresetBundle.hpp:704-708`),
  matching by file identity (`PresetBundle.cpp:581-611`).
  - One match gives the type.
  - A second type that matches fails with `Preset type is ambiguous`.
  - Two presets of one collection for the same file fail at once with
    `Preset identity is ambiguous`.
  - No match fails with `Preset type could not be resolved`.
- These failures print
  `operator(): can not resolve preset <file>: <reason>` and end with
  `CLI_CONFIG_FILE_ERROR` (exit 251, `return_code` -5).
- `OrcaSlicer.cpp:2430-2434`: a `--load-filaments` file with another resolved
  type logs `unknown config type <type> of file <file> in load-filaments` and
  ends with the same code, without a stderr line.

Without `--datadir` the data directory is empty: vendors come from a relative
`system` directory (`PresetBundle.cpp:3327`), whose absence ends with the
directory error, and user presets from `/user` (`PresetBundle.cpp:1424`).

A file linked into two collection folders matches both only if it loads in
both. With a parent it loads only where that parent exists, so it stays
unambiguous.

## Ares destination

- `crates/ares-core/src/profiles/catalog/source_records/preset_type.rs`:
  `LoadedPresetSources::file_kind`, the port of the type probe over the loaded
  records. `parse_file` in `profiles/load_settings.rs` uses it, so slicing,
  export and inspection share one rule.
- `Catalog::admit_document` replaces the config of every file without a type,
  also one without a parent.
- `crates/ares-core/src/slice_error.rs`: the two type reasons beside the
  existing admission reasons.
- `crates/ares-cli/src/preset_sources.rs`: load the collections for every file
  without a type, then check the types in upstream order, so a wrong type in
  `--load-filaments` is logged like Native.

- `crates/ares-core/src/profiles/catalog/source_records.rs`: a user printer that
  authors no `thumbnails` along its parents keeps the default's own spelling, as
  vendor printers already do. Upstream normalizes only an authored value
  (`PrintConfig.cpp:10046-10073`).

## Deferred

- Log lines of the collection loader itself (`Preset.cpp:1937,1952`: a missing
  parent, removed keys). Typed files have the same gap.
- Explicit types other than `machine`, `process` and `filament` keep their
  current error.
- A `from: system` file next to a vendor manifest that cannot be loaded keeps
  the manifest error of a typed file.
- `--uptodate-settings` and `--uptodate-filaments` files: they must carry the
  project's system preset name, which the GUI never gives to a user preset.

## Verification

Native-backed tests in both parity lanes compare exit code, stdout, stderr,
`result.json` and the complete G-code, and for refusals the log file. They
cover all three preset kinds for a saved project and an STL, a process without
a parent, a loose copy for each option, a user file without `--datadir`, both
ambiguous cases, a process given as a filament, and the export routes for user
presets.
