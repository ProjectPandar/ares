# Empty filament palette in slot resize and preset-name sizing

## Boundary

Upstream pads a short `filament_colour` by duplicating its first
entry: `PresetBundle::set_num_filaments` resizes the colour and
colour-type vectors through `ConfigOptionVector::resize`
(`PresetBundle.cpp:4349,4355`), which duplicates `values.front()`
for a non-empty vector (`Config.hpp:687-715`; the comment there
says "last", the code takes front), and syncs multi-colour from the
colours (`PresetBundle.cpp:4351-4354`). For an **empty** vector the
same resize throws `ConfigurationError` (`Config.hpp:698-700`), and
config load refuses an empty palette earlier still
(`PresetBundle.cpp:6188-6191`), sizing `filament_settings_id` from
the colour count (`PresetBundle.cpp:6331-6332`).

Ares already matches the non-empty pad (`FilamentSlotState::normalize`
duplicates the first colour and colour type,
`crates/ares-core/src/profiles/filament_slots.rs`). One invented
fill covers the empty case, which no shipped preset or default
produces (the registered default is a single-entry palette,
`PrintConfig.cpp:3061-3066`):

1. `normalize` falls back to an empty string when the palette or
   the colour-type list is empty (`filament_slots.rs`, the two
   `unwrap_or_default()` resizes).

`normalize_preset_filament_config` sizes `filament_settings_id` to
the colour count when the palette decodes non-empty, and to the
diameter count when it decodes to zero entries
(`crates/ares-core/src/project/raw_settings/filament_variants.rs`).
That zero-colour fallback is kept: upstream applies the
full-print-config defaults (whose `filament_colour` default has one
entry) before the load sizing at `PresetBundle.cpp:6188-6191`, so
that step sees the default entry, while Ares's load boundary can
see the key absent. Its `PresetBundleLoad` callers are
`crates/ares-core/src/project/load/settings.rs`,
`crates/ares-core/src/project/domain/profile_input/three_mf.rs`
and the non-composed branch of
`crates/ares-core/src/project/domain/preset_refresh.rs`.

## Included

- `normalize` returns an error when a resize is needed but the
  palette is empty, mirroring the upstream throw shape with a
  plain message. The non-empty front pad is unchanged.
- The preset-name sizing in `normalize_preset_filament_config` is
  unchanged: it still falls back to the diameter count when the
  palette decodes to zero entries (see Boundary).
- The stale comment citing the end-of-load lines as padding is
  corrected: those lines only call `set_num_filaments`; the pad
  semantics are in `ConfigOptionVector::resize`.

## Deferred

- The GUI add-filament colour fill for newly created slots.
- The caller-less `SliceOptions::set_num_filaments` surface.
- Any alignment of refusal wording for empty palettes.
