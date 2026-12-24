# More `--load-filaments` entries than embedded 3MF filaments

Upstream boundary: `OrcaSlicer.cpp` CLI filament merge (`:1893`, `:2528-2529`,
`:2793-2816`, `:3510-3832`) and `Config.hpp` vector resize/`set_at`
(`:451-459`, `:542-579`). Supersedes the deferred item in
`2026-11-10-3mf-loaded-filament-count.md` that kept a rejection when the
loaded list exceeded a nonzero embedded count.

## Upstream behavior

- `filament_count` is the embedded `filament_settings_id` length
  (`OrcaSlicer.cpp:1893`), except that a zero count takes the loaded list
  length (`:2528-2529`). Loading more files never raises it and never rejects:
  every loaded slot reaches the merge loop with its 1-based slot index.
- Identity vectors (`filament_settings_id`, `filament_ids`) are written with
  `ConfigOptionVector::set_at` (`OrcaSlicer.cpp:3593-3622`): when the slot is
  past the stored vector, `set_at` grows to `index + 1`, filling new elements
  with the current first element (`Config.hpp:451-459`). The embedded middle
  of an interior gap therefore stays when it exists.
- Per-variant options (`filament_options_with_variant`) and
  `filament_extruder_variant` for a loaded slot at or past `filament_count`
  read the old offset/count past the embedded tables; in the release build
  these read zero (`OrcaSlicer.cpp:3635-3636`). The loaded values are inserted
  at the front of the vector (`Config.hpp:542-579`) and the final
  `filament_self_index` writes labels for the original `filament_count` slots
  and pads the tail with `1` (`OrcaSlicer.cpp:3836-3847`).
- Ordinary filament vectors are likewise per-slot `set_at`
  (`OrcaSlicer.cpp:3770-3771`): a loaded file's value lands at its slot, and a
  gap after a shorter stored vector takes the current first value. A wiped
  tower decision stays `is_bbl_3mf`-family based (`:2531`).
- Palette growth and its coupled flush-matrix rebuild use the local
  `filament_count` (`OrcaSlicer.cpp:3855-3866`), not the grown settings-id
  length. Device vectors are rebuilt for the project slots only
  (`:3815-3834`).

## Ares destination

- `crates/ares-core/src/project/domain/profile_input/three_mf.rs`: drop the
  selected-count and slot-bound refusals; keep the upstream count and store it
  as `ProjectDocuments::cli_filament_count` for later preparation/validation
  so the embedded count is not replaced by the grown settings-id length.
- `overlay.rs`: grow identifier and ordinary filament vectors with the
  `set_at` front-copy rule; distinguish explicit slots from refreshed gaps.
- `overlay/variant.rs`: append loaded extra slots at the front of per-variant
  vectors and keep the `self_index` tail at `1`.
- `overlay/device.rs`: rebuild device options from the resolved project slots.
- `flush_matrix/preparation.rs` and its callers: pass the CLI count explicitly
  to palette/matrix preparation. Duplicate-preset-preserving names stay in the
  raw and applied config.

## Included / deferred

- Included: more/equal/fewer loaded lists on BBL-family 3MFs for Bambu and
  non-Bambu printers, slice 0/1, interior gaps with and without
  `--load-defaultfila`, single-used vs multi-used models, saved-3MF-with-G-code
  archives, `--export-3mf`, `--export-settings`, `--load-settings`,
  `--load-filament-ids` refusal, wipe-tower plates, and the identity,
  variant, diameter, colour, map and flush columns of added slots.
- Deferred: Native's 4+ extra loaded slots (official 2.5.0 segfaults on the
  out-of-range `new_variant_counts` writes); explicit multi-variant added
  presets whose per-variant option is absent from all original load files keep
  the existing Ares absent-key padding; partial-refresh device/expression
  residuals on BBL projects with only one explicit replacement and the
  pre-existing H2C type-1 tower move split stay separate rows.
