# Repeated `--load-filaments` on a direct STL slice

A top-level `--slice 0` of one STL with explicit machine and process presets accepts two filament presets in separate `--load-filaments` occurrences. The complete G-code and success report match a single semicolon-delimited occurrence under the established producer and elapsed-time normalization. The output directory contains only `plate_1.gcode` and `result.json`. This holds with both occurrences before `--slice`, both after it, or one on either side. With `--load-filament-ids 2`, reversing the occurrences changes which preset supplies the active filament's start G-code, but the selected slot remains 2.

## Native rule

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) registers `load_filaments` as `coStrings` in `src/libslic3r/PrintConfig.cpp:13078–13082`. `src/libslic3r/Config.cpp:1864–1894` clears vector defaults on the first occurrence and appends each occurrence's decoded elements. `src/OrcaSlicer.cpp:1381,1929–1936,2368–2369,2418–2420` reads the resulting vector, checks the requested STL slot against its length, and loads the presets in slot order.

Use the top-level `--load-settings` parsing pattern: split each `--load-filaments` occurrence on `;` and append its entries in argv order. Keep omission distinct from an explicit list, retain empty entries in their original positions, and pass the parsed labels to the existing preset readers and slot validation. A single empty or space/tab-only value retains its existing admission behavior. No change to empty-slot filling, saved-project preset handling, `--load-defaultfila`, Native quoting, other vector options, or the `ares slice` subcommand is part of this change.
