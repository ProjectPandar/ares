# Per-slot retained filament refresh with saved-project replacement

## Native behavior

Pinned OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/OrcaSlicer.cpp:2420–2458` loads explicit `--load-filaments` files in positional order and records only nonempty replacement slots in `load_filaments_index`.
- `OrcaSlicer.cpp:2778–2785` makes `--uptodate` refresh unlisted project values and initializes the per-entry refresh marker vector.
- `OrcaSlicer.cpp:2787–2817` walks every retained project filament slot. It skips a slot already present in `load_filaments_index`, resolves that slot's current system filament, inserts the resolved config at the slot's ordered position, and marks the inserted entry as refreshed. This is a general slot walk; it has no two-slot or fixed-count branch.
- `OrcaSlicer.cpp:3575–3578` treats an entry as an explicit replacement only when it is supplied and is not marked as a refresh. A refreshed entry therefore uses retained-project merge semantics while a listed entry keeps replacement precedence.
- `OrcaSlicer.cpp:3670–3681` preserves the declared project keys only for refreshed entries, including per-variant values; an explicit replacement does not enter that retention branch.
- `OrcaSlicer.cpp:3804–3811` rewrites only the refreshed entry's `different_settings_to_system` column after released values are applied.

The resulting contract is per-slot: an explicit replacement owns its listed slot, while `--uptodate` refreshes each unlisted retained slot from its current system filament. Retained and refreshed filament start/end G-code follow the same per-slot decision.

## Ares boundary and implementation

For positional saved BBL-family 3MF input, use the existing loaded-preset composition and retained refresh object. Do not add a new CLI route, a two-filament special case, or a slot-count-dependent branch.

The implementation must:

1. retain the admitted project's filament identities and slot order;
2. build a general vector of filament entries for every retained slot;
3. leave an explicit `--load-filaments` entry as a replacement and mark only entries synthesized for unlisted slots as refreshed;
4. apply retained dirty-key and variant restoration only to refreshed entries;
5. preserve explicit replacement values and replacement G-code in their slots; and
6. rewrite only the changed refreshed slot's authored-difference column.

The existing machine/process retained refresh and explicit filament replacement behavior remain in scope. The existing explicit-file validation, resource catalog fallback, saved-project identity handling, selected-plate (`--slice N`) and all-plate (`--slice 0`) routes, result reporting, and inactive refresh behavior remain unchanged. Export, placement, direct STL, GUI/WASM, and other subcommands are outside this slice.

## Verification

Use a saved two-slot BBL-family 3MF with deliberately distinct saved filament values and G-code. Replace one slot with an explicit filament file and activate `--uptodate`; Native must preserve the replacement slot and refresh the other slot. Cover `--slice 0` and `--slice 1` in both official and seeded lanes. Native runs first in every lane.

Compare exit status, output inventory, elapsed-normalized `result.json`, and whole G-code after removing only the generator line. Controls cover omission, explicit replacement without refresh, and full retained refresh. The premise case must prove that the replacement slot remains explicit while the other slot changes from its saved values to its system preset values, including retained/refreshed filament G-code.
