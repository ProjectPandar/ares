# ARD 0123: refuse more loaded filament files than the project embeds

## Upstream boundary

`OrcaSlicer.cpp:3512-3561` builds `old_start_indice`,
`old_variant_counts`, and `new_variant_counts` with `filament_count`
entries from the embedded `filament_settings_id` (`:1893`). The
`--load-filaments` overlay indexes and writes these vectors at
`[filament_index - 1]` and derived offsets without growing them past
`filament_count` (`Config.hpp:451-459,542-579`, `OrcaSlicer.cpp:3815-3866`).

## Native evidence (2.5.0, Ender-3 project)

Native only uses the loaded count when `filament_count == 0`
(`OrcaSlicer.cpp:2528-2529`); it never raises `filament_count` for loaded
files and never rejects.

| Case | Native result |
|---|---|
| 2 embedded + 1, 3 embedded + 1 (`--export-settings`) | exit 0; per-variant values of the last loaded file overwrite the front slots (files 201/202/203 give `nozzle_temperature` 203,201,202), so filament 1 prints with filament 3's value |
| 1 + 1, 5 + 1, 8 + 1 | thousands of garbage entries, up to 30 GB memory |
| 4 + 1, 6 + 1, 7 + 1 | crash |
| 5 + 1 with `MALLOC_PERTURB_=165` | changes from garbage to a crash |

The out-of-range reads/writes are undefined behaviour whose output depends
on allocator state, so it is not ported.

## Decision

Ares refuses deterministically when:

- loaded filament files exceed the embedded `filament_count`, or
- a gap list's last targeted slot is at or beyond the embedded count.

The refusal is the typed `SliceError::LoadedFilamentsExceedProject { loaded, embedded }`
with the message:

`loaded filament selection has <loaded> slots but the project embeds <embedded>; load at most <embedded> files or add the filament to the project first`

The CLI returns exit 1, writes the message to stderr with empty stdout, and
creates no output file. Projects with `N` embedded filaments and `1..=N`
loaded files keep Native parity (only in-range overlays).

## Included / deferred

Included: the typed refusal and its CLI test. Deferred: Native's UB output for
`N+1` or gap lists reaching past `filament_count`.
