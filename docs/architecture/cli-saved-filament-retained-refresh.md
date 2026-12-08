# Retained preset refresh with saved-project filament replacement

## Native behavior

Pinned OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/OrcaSlicer.cpp:2420–2458` loads explicit filament files with their slot indices. `:3569–3573` distinguishes these replacements from refreshed retained filaments: a loaded slot uses the replacement, not the retained preset or its dirty keys.
- `:2539–2542,2554–2602,2605–2617` reads named machine/process refresh files when `--uptodate` is active on a saved BBL-family 3MF. The respective original kind remains eligible when no replacement of that kind was supplied. An explicit filament does not disable either kind's refresh.
- `:2778–2779,3165–3200` fills retained printer/process options from the system catalog when there is no replacement or flat refresh file for that kind. With `--uptodate`, the fallback can update unlisted values; separately owned bookkeeping keys are excluded. `:3239–3243,3389–3393` apply supplied flat refresh presets using the saved dirty-key sets.

## Ares boundary

For a positional saved BBL-family 3MF, carry retained machine/process refresh into the existing loaded-preset composition when `--uptodate`, an explicit `--uptodate-settings` list, and a `--load-filaments` replacement are present without `--load-settings`. This applies to both the selected plate (`--slice N`) and the all-plate preflight (`--slice 0`). Use the admitted project's retained identities and existing explicit-file validation, resource fallback, and core refresh merge; do not reopen geometry or synthesize a preset selection. Do not refresh a supplied replacement slot or change the decoded list's indices.

Leave the inactive-list behavior, no-replacement refresh, simultaneous `--load-settings` replacement, refresh of other filament slots, export, and bed-placement changes outside this slice. The Ares `slice` subcommand already has its own refresh adapter and is not a new entry point here.

## Verification

Use the existing saved Prusa MK3S refresh fixture with its embedded filament density `1.25`, process penetration `6`, and rod clearance `44`. Native runs first for each public positional CLI case, in the official and seeded lanes. Compare exit, output inventory, elapsed-normalized `result.json`, and complete G-code with only the generator line normalized. The mixed case must retain replacement density `1.35` and have refreshed process penetration `8` and catalog rod clearance `40`. Replacement-only, inactive `--uptodate-settings`, refresh-only, and omission controls distinguish the two independent effects. Prove both mixed selectors fail against the unmodified product before implementing.
