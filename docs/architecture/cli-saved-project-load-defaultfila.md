# Default filament for explicit gaps in saved-project slicing

## Upstream boundary

Pinned OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/PrintConfig.cpp:12799–12802` declares `load_defaultfila`, false by default.
- `src/OrcaSlicer.cpp:1585–1587` reads the flag before loading CLI presets.
- `src/OrcaSlicer.cpp:2379–2413` selects the first non-empty filament filename, and rejects a non-empty list with no filename as `CLI_CONFIG_FILE_ERROR`.
- `src/OrcaSlicer.cpp:2420–2471` replaces each explicit empty list entry with that first filename while retaining list positions.
- `src/OrcaSlicer.cpp:2781–2817` is the saved-project slicing route; the same CLI filament-list expansion must happen before its replacement settings are composed.

The Native contract is therefore narrow: with `--load-defaultfila` and a nonempty explicit filament list, substitute the first nonempty filename into every empty entry. A list containing only empty entries is an error. Without the flag, preserve each empty position and do not infer a filename or extend the list.

## Rust destination

The seam is the positional saved 3MF route in `crates/ares-cli/src/direct_project.rs`. Both `--slice 0` (the `slice_plates` batch route) and `--slice N` (the selected-plate replacement route) must apply the same expansion before calling the existing Ares preset-composition boundary. Keep the list length and slot indices unchanged. Reuse the same invalid-preset failure/report path as direct STL. Do not alter embedded saved-project filaments when no explicit replacement list is supplied.

Defer refresh, `--slice` subcommand behavior, export, STL behavior (already specified by `cli-load-defaultfila.md`), and short-list inference beyond explicit empty entries.

## Verification

Use the accepted saved 3MF fixture with embedded `A;B` filament slots and explicit replacement presets. Compare Native first, then Ares, for `--slice 0` and `--slice 1`:

1. omitted flag with `A;` (control: embedded `B` remains);
2. omitted flag with `A;A` (control: explicit expansion);
3. `--load-defaultfila` with `A;` (must equal `A;A` in complete normalized G-code and report);
4. `--load-defaultfila` with `;;` (must exit 251, write only `result.json`, and report `return_code=-5`).

Normalize only the generator banner in G-code and elapsed fields in `result.json`. Preserve Native-first evidence in official and seeded lanes. No code change is authorized until the failing-first tests demonstrate the Ares gap.
