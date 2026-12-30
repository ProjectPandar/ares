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

## System printer check (2.5.5)

The full 2.5.5 catalog was compared with the reference (W43
`printers-255/results.jsonl`: list1 system preset, list2 user preset inheriting
the system printer, whole config block and `different_settings_to_system`).
All 1248 instantiable system printers over 72 vendors were covered.

| Group | Rows | Vendors | Keys differing | State |
|---|---:|---|---|---|
| List 1 system presets | 1248 | 72 | none of the variant vectors | equal (the 28 list1 rows with other causes are not variant vectors) |
| List 2 user presets, diff column | 181 (168 base + 13 variants) | 15: Creality, FELIX Printers, Flashforge, iQ, Lulzbot, M3D, Namma, Pragostroj, Prusa, Ratrig, Snapmaker, UltiMaker, Volumic, WonderMaker, Z-Bolt | `different_settings_to_system` quoted `hotend_cooling_rate;hotend_heating_rate` | fixed by `complete_machine_variants(inherited = true)` above |
| List 2 user presets, effective values | 16 | Namma only | `hotend_cooling_rate`, `hotend_heating_rate`, and their printer diff column | this fix |

The 16 remaining printers are all Namma COPY/MIRROR variants: ANA 300X and
300X V2 and 600X, 0.4/0.6/0.8/1.0 nozzles as offered. No other vendor or key
was hit.

| Vendor | Printers | Key | Native | Ares |
|---|---|---|---:|---:|
| Namma | 16: ANA 300X / 300X V2 / 600X, 0.4-1.0 nozzle, COPY MODE and MIRROR MODE | `hotend_cooling_rate` | `2,2` | `2` |
| Namma | same 16 | `hotend_heating_rate` | `2,2` | `2` |
| Namma | same 16 | `different_settings_to_system` printer column | empty (`;;`) | `"hotend_cooling_rate;hotend_heating_rate"` |

Before this fix, a current-tip re-probe of all 45 system printers whose own or
inherited config has more than one nozzle (`probe45-before.jsonl`, log in
`probe45-before.log`) finds the 16 Namma rows as the only differences, exactly
those three lines per row; after the fix all 45 rows are equal
(`probe45-after.jsonl`, log in `probe45-after.log`). The other 29 rows were
already equal: Bambu Lab H2C/H2D/H2D Pro/X2D 12, Z-Bolt Dual
10, WonderMaker ZR Ultra S 4, Elegoo Neptune 2D 2, UltiMaker S5 Single
Extruder 1. Namma's two-nozzle parents (`Namma ANA 300X 0.4 nozzle` and
siblings) are equal in both engines; only the single-nozzle COPY/MIRROR
children, reached through a user preset, differ.

Cause: `PresetBundle.cpp:8165-8200` extends and normalizes each installed vendor
entry, so the single-nozzle Namma child already has `[2,2]` rates after the
two-nozzle parent's `printer_extruder_variant` length extends them, even though
`Preset::normalize` later reduces the child's variant list to one. A user
preset then starts from that full system config and only pads inherited
vectors (`Preset.cpp:1906-1914`), never truncating them. Ares instead flattened
the user's layers into one raw map and ran `extend_default_config_length` on the
final user layer too; with the child's one-entry variant list that truncated
the parent's `[2,2]` rates back to `[2]`, after which `complete_machine_variants`
(which never shrinks) could not restore them.

## Decision

Ares' loaded-preset field resolution mirrors the vendor flattening order:
`extend_default_config_length` runs after each vendor layer and
`normalize_machine` runs after every instantiated (`instantiation != "false"`)
layer plus once at the end. Parent system presets therefore carry the same
variant count and padded vectors as Native. For a user printer with a parent,
the inherited vendor layers are resolved this way, but the final user layer is
not followed by `extend_default_config_length` over the flattened parent map:
the user file has no provider-side vector to resize, and resizing the already
normalized parent would destroy a longer parent vector when the child has fewer
variants (Namma). Instead apply `complete_machine_variants(..., inherited =
true)` to its resolved fields, the padding the `Preset.cpp:1913` load path
applies; it pads shorter vectors (Sermoon) and never truncates a longer one
(Namma). Parent system preset fields are not additionally padded, and template
layers are not normalized before the final pass.

Included: inherited user printer preset fields used by `--load-settings`
admission and `different_settings_to_system`; both hotend rate keys and any
other `printer_options_with_variant_1` vector shorter than the resolved variant
count. Deferred: process and filament variant padding (no matching upstream
padding call) and no change to effective slicing config values.
