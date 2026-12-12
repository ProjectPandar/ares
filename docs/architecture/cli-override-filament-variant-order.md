# CLI overrides are not re-normalized to per-variant layout after the merge

## Rewrite boundary

Source: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
This slice ports the ordering of three existing upstream steps, without
changing any of them:

1. Load-time layout: `PrintConfigDef::handle_legacy_composite`
   (`libslic3r/PrintConfig.cpp:10046`, ending `:10099` in
   `normalize_filament_values_to_variants`) runs on the loaded config
   (`libslic3r/Config.cpp:1153,1245,1334,1516`). A filament-variant key
   stored once per filament, or once overall, is laid out once per
   filament variant of `filament_self_index`
   (`PrintConfig.cpp:11402`, `map_variant_indices` `:817-831`). The key set
   is `filament_options_with_variant` (`PrintConfig.cpp:10153`).
2. CLI merge: `OrcaSlicer.cpp:4168` applies the CLI extra config over the
   loaded config (`m_print_config.apply(m_extra_config, true)`), recording
   changed keys in `different_settings_to_system` (`:4157-4223`), then
   `:4226` calls `normalize_fdm()`. `normalize_fdm`
   (`PrintConfig.cpp:10348`) does not re-run the load-time layout: a CLI
   list keeps the exact length the user typed.
3. Slice-time gather: `PrintApply.cpp:1426-1456` runs
   `update_values_to_printer_extruders` (printer/process variant keys,
   `PrintConfig.cpp:11632`) and
   `update_values_to_printer_extruders_for_multiple_filaments`
   (`PrintConfig.cpp:11855`). The gather (`gather_option_values`,
   `:11836-11853`) reads per-filament slot indices and keeps the first
   value for an out-of-range index, matching `get_at` (`Config.hpp:676-680`)
   and the `set_to_index` fallback (`Config.hpp:612`, used by
   `set_variant_override`, `PrintConfig.cpp:11392`).

Destination boundary: the two Ares call sites that build typed settings
from a raw map plus `ConfigOverrides` —
`crates/ares-core/src/project/load/settings.rs` (`resolve`) and
`crates/ares-core/src/project/domain/preset_refresh.rs`
(`apply_project_config` / `store_bound_project_config`). Both already port
step 1 (`project/load.rs:219` load-time normalization) and step 3
(`options/project_variants/select.rs` `select_stride` first-value
fallback, `options/project_variants/index.rs` slot indices). Only their
ordering relative to step 2 is wrong: each merges overrides first, then
calls `complete_filament_variant_defaults`
(`project/raw_settings/filament_variants.rs:53-70`), whose trailing
load-time layout re-expands an override list whose length equals the
filament count (or 1) to per-variant slots.

## Measured divergence

Fixture: `tests/parity/remaining-filament-variants/distinct.3mf` resaved by
Native (2 filaments x 2 variants, `filament_self_index=[1,1,2,2]`,
variants Std/HF/Std/HF, printer `nozzle_volume_type=[High Flow]`,
`filament_map=[1,1]`). Gather indices are `[1,3]`.

- `--filament-retraction-length=1.9,2.9`: Native footer `2.9,1.9`
  (index 1 reads `2.9`; index 3 out of range keeps first `1.9`). Ares
  footer `1.9,2.9` — the re-layout expanded the list to
  `[1.9,1.9,2.9,2.9]` before gathering. Same swap for
  `nozzle_temperature=211,222`, `filament_flow_ratio=1.11,1.22` and
  `filament_max_volumetric_speed=13,19`.
- Controls already byte-equal in both lanes: single value (broadcast by
  the gather fallback), length-3 list (`[2.9,1.9]` via fallback),
  length-4 list (per-slot), and `outer_wall_speed` (process variant key,
  gathered by the printer-extruder path, never re-laid-out).
- Route measurement: the direct saved-project CLI route
  (`--slice 0 saved.3mf` with print options) reaches the typed build
  through `preset_refresh.rs` (`apply_project_config` ->
  `store_bound_project_config`), with `settings.rs` `resolve` firing only
  with empty overrides during profile load. Both sites share the helper
  and the same ordering defect; the API load route (`resolve` with
  overrides) has the same gap by the same code path.

## Chosen mechanism: one shared materialization path

Both callers build the typed-build map through one shared function
(`materialize_with_overrides` in
`crates/ares-core/src/project/raw_settings/filament_variants.rs`) that
mirrors the upstream single map: clone the documents raw before the
recording override apply, complete missing defaults and insert the
override entries on the clone, run the caller's post-processing on both
maps, then copy the recorded `different_settings_to_system` from the
documents raw into the clone. The copy mirrors upstream recording into
`m_print_config` itself (`OrcaSlicer.cpp:4168,4170-4223`); Ares keeps the
documents raw separate from the typed-build clone, so the recorded
columns must be copied for the typed build to serialize the same map.
The path runs identically with empty overrides (no entries inserted, the
recording apply is a no-op), and the surrounding cohort must confirm
byte-identical output on that path.

The post-processing closures stay caller-specific because the upstream
load moments differ:

- Load route (`load/settings.rs`): wire-shape normalization
  (`Config.hpp:868-887`), `handle_legacy_after_merge` only when overrides
  are present (later serialized write, `Config.cpp:602`; bookkeeping
  normalization keyed on the override set), then scalar-array binding
  (`Config.cpp:945-1001`).
- Preset-refresh route (`preset_refresh.rs`): unconditional
  `handle_legacy` (`set_deserialize`, `Config.cpp:577-579`), then
  wire-shape normalization. The catalog-refresh caller runs wire-shape
  normalization only: no override apply and no legacy pass
  (`OrcaSlicer.cpp:3736-3772` copies bound options without rebinding).

A skip set passed to `complete_filament_variant_defaults` was rejected:
it encodes the ordering exception key-by-key instead of restoring the
upstream sequence once, and it would leave two completion orders in
place.

Non-goals and deferred behavior:

- Load-time layout itself (`load.rs:219`) is unchanged, as are the typed
  gather and the direct/import routes that never re-layout.
- Filament-variant keys absent from a saved project serialize at their
  typed length in Ares while upstream's gather expands them per filament
  in the footer; tracked fixtures carry the keys, so controls are equal.
  That baseline serialization gap is a separate slice.
- Object/region `set_to_index` overrides are not exercised here.

## Verification

Failing-first parity tests (both lanes, Native-resaved input): saved
multi-variant project sliced with direct CLI print options —
`filament_retraction_length` list2, `nozzle_temperature` list2 and
`filament_flow_ratio` list2 must fail first (footer order), while single,
list3, list4 and `outer_wall_speed` controls pass before and after. The
code commit touches no test files; focused cases and a surrounding cohort
run on the final tip in both lanes with zero pass-to-fail.
