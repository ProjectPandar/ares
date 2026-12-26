# Multi-Filament Overlay Default Fallback on Non-BBL `.3mf` Inputs (`OrcaSlicer.cpp:3293-3301, 3566-3570`)

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:3293-3301`:
  - `CLI::run` overlays each `--load-filaments` preset onto a `DynamicPrintConfig` initialized from `FullPrintConfig::defaults()` via `opt->set_at(src_opt, index - 1, 0)`.
  - When filament slot `j` sets a vector filament option (for example `activate_chamber_temp_control`) that filament slot `i` omits and the input `.3mf` has no `Metadata/project_settings.config` (non-BBL `.3mf` such as PrusaSlicer or CAD exports), slot `i` retains the option's registered `FullPrintConfig` default element 0 rather than becoming JSON `null`.
- `OrcaSlicer/src/OrcaSlicer.cpp:3566-3569`:
  - Before per-slot overlay of `filament_options_with_variant`, `CLI::run` calls `m_print_config.option(opt_key, true)` for every variant key defined by any loaded filament so absent embedded variant options start as a single-element `FullPrintConfig::defaults()` vector (for example `["10"]`, yielding `10,nil` rather than `nil,nil` when slot 0 omits the key and slot 1 sets `["nil"]`).

## Ares Destination Boundary

- `crates/ares-core/src/project/domain/profile_input/overlay/filament_slot.rs`:
  - Extract `registered_default_element(key)` decoding element 0 of `options::registry::option_definition(key)` via `options::json_deserialize::decode`.
  - In `filament_slot`, fall back to `registered_default_element(key)` before `RawConfigValue::Null` when neither the slot's loaded filament preset nor `embedded_raw` supplies `key`.
- `crates/ares-core/src/project/domain/profile_input/overlay/variant.rs`:
  - In `SparseVariants::values`, seed absent embedded variant options with their single `registered_default_element(key)` before applying per-slot replacements.
- `crates/ares-core/src/project/domain/profile_input/overlay.rs`:
  - Update the overlay comment to reflect registered option default fallback instead of leaving `Null` placeholders.

## Included Upstream Behavior

- Non-BBL `.3mf` inputs sliced with multiple `--load-filaments` presets where only a subset of filaments define a registered non-variant or per-variant filament vector option deserialize cleanly and match Native `FullPrintConfig` defaults in the omitted slots.

## Deferred Upstream Behavior

- Unregistered / unknown filament keys absent from `options::registry::option_definition` continue to fall back to `RawConfigValue::Null`.
