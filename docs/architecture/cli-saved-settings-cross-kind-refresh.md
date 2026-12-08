# Per-kind retained refresh with saved-project settings replacement

## Native behavior

Pinned OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

- `src/OrcaSlicer.cpp:2278–2352` parses `--load-settings` files by kind, rejects duplicate machine or process files, and records replacement identities in `new_printer_name` and `new_process_name`.
- `OrcaSlicer.cpp:2539–2617` validates supplied refresh files against the saved system identities, then stages each only if the corresponding replacement identity is empty.
- `OrcaSlicer.cpp:2778–2779` and `:3165–3200` apply retained catalog defaults to machine and process kinds that have neither a replacement nor a flat refresh file.
- `OrcaSlicer.cpp:2420–2458` and `:3569–3573` give explicit filament files precedence in their indexed slots.

## Ares boundary

For a positional saved BBL-family 3MF, when `--uptodate` and `--uptodate-settings` are active alongside `--load-settings` and/or `--load-filaments`, pass one retained Native refresh object through the existing loaded-preset composition. The composition must skip refresh for every kind explicitly supplied by a replacement file and apply refresh to unsupplied kinds. Explicit replacement values and slot indices remain authoritative.

Use the existing loaded-preset path for selected-plate (`--slice N`) and all-plate (`--slice 0`) positional slicing, including its explicit-file validation, output and report behavior, and inactive-list handling. The scope is machine and process refresh with an explicit settings list. Export, bed placement, partial filament-list refresh, and other subcommands are outside this scope.

## Verification

Use the Prusa MK3S saved-project fixture from the filament replacement tests. Native runs first in official and seeded lanes, for selectors 0 and 1. Compare exit status, output inventory, elapsed-normalized `result.json`, and whole G-code after removing only the generator line. Controls cover omission, refresh-only, replacement-only, inactive refresh, and cross-kind combinations. Cross-kind machine replacement plus process refresh must retain the replacement machine value while applying refreshed process values. Process replacement plus machine refresh must do the inverse.
