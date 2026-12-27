# Preset edge-value load parity

## Upstream boundary

`ConfigBase::load_from_json` (`Config.cpp:939-1058`) parses each preset entry
through `handle_legacy` and `set_deserialize`; `Config.hpp` defines the vector
readers (`676-680` clamp, `1748-1773` points groups, `2185-2190` exact enum
lookup, `450-473` `set_at`). `OrcaSlicer.cpp:3571-3775` applies loaded
filament entries: scalar options are skipped (except bookkeeping conditions),
`filament_options_with_variant` entries splice variants, and other vector
options use `set_at(slot, 0)` on the existing full config. `Config.cpp:886-929`
flattens JSON arrays; scalar enum whitespace fails the exact lookup and takes
the default substitution (`Config.cpp:685-698`). `OrcaSlicer.cpp:3200-3206`
allocates the process/machine `different_settings_to_system` columns before
the filament loop; `Config.hpp:450-459` fills an empty destination segment from
its first value.

## Ares destination

- `profiles/catalog/raw.rs` admits filament fields through the legacy target's
  option kind, so old process selectors and scalar process keys in a filament
  preset follow the same skip path as current scalar keys.
- `profiles/catalog/compose.rs` and `profiles/catalog/cli_slots.rs` apply
  non-variant filament vectors with `set_at` on the machine/process raw value
  rather than copying the whole filament vector.
- `options/config_types/vector.rs` clamps nullable vector `get_at` reads
  without panicking on an empty vector; `options/json_deserialize/substitutions.rs`
  checks scalar enum keys without trimming before taking the default.
- `options/model_config_deserialize/wire.rs` and `project/settings_export.rs`
  keep raw points groups tokens and canonicalize them as points, matching
  `ConfigOptionPointsGroups::deserialize` and `vserialize`.
- `profiles/fragment/metadata.rs` accepts string or array compatibility
  metadata for every preset kind; `project_slice/compatibility.rs` accepts an
  empty `compatible_printers` entry like the synthetic shell printer's empty
  inherits lookup in `Preset.cpp:968-971`.
- `arrangement/params.rs` treats an empty bed polygon as an origin bounds
  instead of panicking.
- `profiles/project_refresh/filament.rs` seeds bookkeeping columns and reports
  an empty destination vector as a clean error instead of indexing element 0.
- `project/domain/profile_input/stl_settings.rs` keeps the supplied process
  `different_settings_to_system` column length and avoids growing past it.

## Contract

Both CLI lanes (`official`, `seeded`) must match Native exit code, stderr and
exported settings for these edge values; where Native aborts, Ares must return
a clean error rather than panic.
