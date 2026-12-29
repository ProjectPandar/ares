# ARD-0141: Inherited printer presets pad per-variant hotend rates

## Upstream boundary

- `PrintConfig.cpp:8891-8899` registers `hotend_cooling_rate` and
  `hotend_heating_rate` as `coFloats` nullable with default `{2}`.
- `PrintConfig.cpp:10304-10305` puts both keys in
  `printer_options_with_variant_1`, so `DynamicPrintConfig::get_parameter_size`
  (`:10600-10620`) sizes them by the printer variant count, not by
  `extruder_option_keys`.
- `Preset.cpp:355-389` (`pad_printer_variant_vectors`) pads inherited
  `printer_options_with_variant_1` vectors to `printer_extruder_variant.size()`
  and `printer_options_with_variant_2` vectors to twice that size. It never
  truncates.
- `Preset.cpp:1906-1914` calls `pad_printer_variant_vectors` when loading a
  user preset with an inherited parent. The vendor-profile flattening path
  (`PresetBundle.cpp:8165-8200`) applies `extend_default_config_length`, then
  returns before `Preset::normalize` for `"instantiation": "false"` templates
  (`:8190-8195`), and normalizes instantiated entries at `:8200`; it never
  calls `pad_printer_variant_vectors`.
- `PrintConfig.cpp:10671-10687` (`set_num_extruders`) resizes
  `extruder_option_keys` and `printer_options_with_variant_2`, but not
  `printer_options_with_variant_1`. Thus a two-nozzle system printer whose
  profile has no authored hotend rates keeps the one-value default `{2}` after
  vendor flattening, while a user preset inheriting it is padded to `[2,2]`.
- `OrcaSlicer.cpp:2207-2240` computes the printer column of
  `different_settings_to_system` as `resolved.diff(parent->config)`, so the
  one-value parent and two-value inherited user preset differ in exactly
  `hotend_cooling_rate` and `hotend_heating_rate`.

## Native evidence (2.5.5)

`Creality Sermoon D3 Pro 0.4 nozzle` has `"nozzle_diameter": ["0.4,0.4"]`.
`Config.cpp:1028-1064` joins array entries with commas and deserializes the
result as two floats, so the printer has two nozzles. A user machine preset that
only inherits it produces:

`; different_settings_to_system = ;;"hotend_cooling_rate;hotend_heating_rate"`

The effective config block has `hotend_cooling_rate = 2,2` and
`hotend_heating_rate = 2,2` in both engines; only the inherited user preset's
diff column differs. Process and filament presets do not have this padding
step (`pad_printer_variant_vectors` only touches printer variant keys), so
their columns are unaffected by this rule.

## Decision

Ares' loaded-preset field resolution mirrors the vendor flattening order:
`extend_default_config_length` runs after each inherited layer and
`normalize_machine` runs after every instantiated (`instantiation != "false"`)
layer plus once at the end. Parent system presets therefore carry the same
variant count and padded vectors as Native. When the loaded preset is a user
printer with a parent, apply `complete_machine_variants(..., inherited = true)`
to its resolved fields, the padding the `Preset.cpp:1913` load path applies.
Parent system preset fields are not additionally padded, and template layers
are not normalized before the final pass.

Included: inherited user printer preset fields used by `--load-settings`
admission and `different_settings_to_system`; both hotend rate keys and any
other `printer_options_with_variant_1` vector shorter than the resolved variant
count. Deferred: process and filament variant padding (no matching upstream
padding call) and no change to effective slicing config values.
