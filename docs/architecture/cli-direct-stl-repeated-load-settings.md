# Repeated `--load-settings` on a direct STL slice

A direct `--slice 0` of one STL, with an existing output directory and an explicit filament preset, accepts a machine and process preset in separate `--load-settings` occurrences. The result matches one `--load-settings 'machine.json;process.json'` occurrence: the complete G-code and success report match under the established producer and elapsed-time normalization, and the output directory contains only `plate_1.gcode` and `result.json`. This holds when both occurrences precede `--slice`, both follow it, or one is on each side.

## Native rule

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) registers `load_settings` as `coStrings` in `src/libslic3r/PrintConfig.cpp:13072–13076`. `src/libslic3r/Config.cpp:1864–1894` records the key's first occurrence for action order, clears vector defaults on that occurrence, and appends each occurrence's decoded elements to the vector. `src/OrcaSlicer.cpp:1373,2280` reads and iterates the resulting list. A `--slice` token between occurrences does not truncate that list.

Make the top-level argument append in Clap. Split each occurrence at `;` and concatenate the elements in occurrence order. Keep omission distinct from an explicitly supplied list and pass the parsed list to the existing preset reader. Route admission and preset loading do not need a separate repeated-argument rule. Other top-level consumers use the same parsed value; their route-specific behavior and the `ares slice` subcommand's argument surface are not part of this witness. Native C-style quoting is outside the existing Rust list syntax and is not added here.

## Deferred vector options

The same Native append rule applies to the other `coStrings` CLI options `--load-slicedata`, `--load-filaments`, `--uptodate-settings`, `--uptodate-filaments`, `--downward-settings`, `--metadata-name`, and `--metadata-value`. It also applies to the `coInts` CLI options `--skip-objects`, `--clone-objects`, and `--load-filament-ids` (`PrintConfig.cpp:12746,13078–13116,13191–13195,13235–13246`). Their repeat behavior, including each option's own separators, empty slots, and validation, is deferred.
