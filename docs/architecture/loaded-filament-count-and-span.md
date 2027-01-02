# Loaded Filament Count Binding and Overlay Span

## Upstream boundary

All line references are to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/OrcaSlicer.cpp:1759, 1823, 1893, 2528-2529`: `filament_count` starts at
  `0`, is seeded from `current_filaments_name.size()` only inside
  `if (is_bbl_3mf)` (`:1893`), and takes `load_filament_count` when
  `filament_count == 0` (`:2528-2529`). One extra loaded file beyond a nonzero
  embedded `filament_count` writes the extra slot like Native; two or more
  extra reads stay refused with `LoadedFilamentsExceedProject`
  ([ard-0123-loaded-filament-refusal.md](ard-0123-loaded-filament-refusal.md)).
- `src/OrcaSlicer.cpp:3593-3622`: during `--load-filaments` overlay,
  `filament_settings_id` and `filament_ids` are written per loaded filament
  slot up to the loaded span, even when `embedded_count == 0` (such as an empty
  embedded `filament_settings_id` array or a shorter embedded `filament_ids`
  vector).
- `src/OrcaSlicer.cpp:3855-3863`: palette padding (`filament_colors_grown`)
  compares `filament_colour.size()` against `filament_count`, not against the
  raw length of `filament_settings_id` in `m_print_config`. When a non-BBL 3MF
  embeds two `filament_settings_id` entries but loads one filament,
  `filament_count` is `1`, so a 1-entry `filament_colour` is not padded to `2`.

## Ares destination boundary

- `crates/ares-core/src/project/domain.rs`, `import_slice.rs`,
  `plate_selection.rs`, `profile_input.rs`, `profile_input/three_mf.rs`: store
  and bind the resolved `cli_filament_count` on `Project` when loading a 3MF
  with profiles, and return it from `Project::cli_filament_count`.
- `crates/ares-core/src/options/flush_matrix/context.rs`, `preparation.rs`,
  `project/export/project_settings.rs`, `project_slice/preset_stages.rs`: bind
  `filament_count` onto `PreparationContext` and pass `Option<usize>` into
  `flush_matrix::prepare_palette` so palette growth and `recoloured` use the
  upstream `filament_count`.
- `crates/ares-core/src/project/domain/profile_input/overlay.rs`: size
  `filament_settings_id` and `filament_ids` using
  `embedded_len.max(embedded_count).max(loaded_span)` so loaded slots survive
  when `embedded_count == 0`.
- `crates/ares-cli/src/export_3mf/errors.rs`: route `LoadedFilamentsExceedProject`
  through `slice_error_to_failure` so `--export-3mf` and `--uptodate --export-3mf`
  return ARD-0123 exit `1` instead of generic export failure exit `243`.

## Included vs deferred behavior

- **Included**: binding `filament_count` across `Project`,
  `PreparationContext`, `prepare_palette`, `recoloured`, and `preset_stages`;
  preserving loaded `filament_settings_id` / `filament_ids` across
  `loaded_span` when `embedded_count == 0`; and multi-action ARD-0123 refusal
  coverage across `--export-settings`, `--export-3mf`, `--slice`,
  `--slice --export-3mf`, and `--uptodate` variants (plus sparse `;` refusal).
- **Deferred**: sparse `--load-filaments` (`;F`) on zero-embedded projects is
  already bounded by ARD-0123 (`last >= filament_count`).
