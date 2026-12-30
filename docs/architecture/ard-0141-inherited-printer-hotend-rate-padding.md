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

## Inherited preset merge (2.5.5)

`Preset.cpp:1907-1914` loads a user preset over its parent in five ordered
steps; `Preset.cpp:2377-2379` performs the same merge for a project-embedded
preset without step 5. Ares ports the rule once in
`profiles/preset_merge.rs::merge_inherited_preset`:

1. The result starts as the complete settings of the parent, after the parent
   has had its own merge (and normalization). Two user levels therefore merge
   the second child over the first child's completed config.
2. Printer only: `extend_parent_extruders_to_child` (`Preset.cpp:282-290`)
   calls `set_num_extruders(child nozzle count)` on the parent when the child
   has more nozzles than the parent. It rebuilds the parent's extruder variant
   lists from `extruder_variant_list` and resizes the extruder option keys and
   `printer_options_with_variant_2`; `printer_options_with_variant_1` keys not
   in `extruder_option_keys` keep their old length.
3. The child alone: `extend_default_config_length(child, false, {})`
   (`Preset.cpp:293-350`). Each child variant list is sized from the child's own
   variant list (printer: `printer_extruder_variant`, else its nozzle count;
   process: `print_extruder_variant`; filament: `filament_extruder_variant`),
   else 1, and the second printer set to twice that length. Resizing repeats
   the vector's first value and truncates a longer vector; no nil-to-default
   replacement runs.
4. `DynamicPrintConfig::update_diff_values_to_child_config`
   (`PrintConfig.cpp:12339-12425`) merges the resized child over the parent.
   The parent's id and variant lists stay; the child's lists are only used for
   the mapping and are skipped as child keys. A child key the parent lacks is
   ignored. Scalars and vectors outside the kind's variant key sets replace the
   parent value completely. Variant vectors map each parent slot by extruder id
   and variant name (`map_variant_indices`/`find_variant_index`): an unmatched
   parent variant takes the child's first variant of the same extruder id; a
   child without a list maps parent variants of the first parent extruder id to
   child slot 0 (all parent slots when the kind has no ids, as for filament);
   mismatched id/variant list lengths leave the parent values. If the parent
   vector length is not `variant_index.size() * stride`, the whole child list
   replaces it. Otherwise matching stride slots copy the child value; a nil
   child slot inherits the parent value except for
   `is_filament_extruder_override_key`, where nil is the child's value.
   The kind names and key sets are `printer_extruder_id`/
   `printer_extruder_variant` with `printer_options_with_variant_1` and `_2`
   (stride 2), `print_extruder_id`/`print_extruder_variant` with
   `print_options_with_variant`, and `filament_extruder_variant` with
   `filament_options_with_variant`.
5. Printer only: `pad_printer_variant_vectors` (`Preset.cpp:355-371`) pads
   nonempty `printer_options_with_variant_1` vectors shorter than
   `printer_extruder_variant.size()` and `printer_options_with_variant_2`
   vectors shorter than twice that size; it never truncates and skips absent
   or empty vectors.

The merge is used by the user layers of `resolved_fields` (CLI data-folder
presets, `compose.rs::merge` for an inherited user preset as its single
resolved layer, and the browser GUI preset collection load), and by the
browser `GuiProfileSliceRequest` composition. `preset_values` and
`resolved_preset_config` return the same merged fields for an inherited user
preset. The previous `skip_user_extend` shortcut is removed: the user
layer is no longer laid directly over the flattened parent; its own vectors
are extended alone, merged by variant, then padded. The earlier sentence that
the user file "has no provider-side vector to resize" was wrong: the original
does resize the child, but the child alone (`Preset.cpp:1911`), before the
values are merged.

Ares currently parses project-embedded presets (`Metadata/*_settings_*.config`)
into `ProjectDocuments.project_presets` and preserves them for reload/export,
and adds the auto-process preset on a BBL machine switch, but it does not
resolve those preset members over their parent; slicing uses the resolved
project settings (`Metadata/project_settings.config`) directly. The project
embedded path therefore does not call the merge yet.

Included: inherited user printer/process/filament preset fields used by
`--load-settings`, browser catalog imports and `different_settings_to_system`;
all variant key sets, id/name mapping and fallback, child-only resizing,
parent nozzle growth and inherited padding. Deferred: project-embedded preset
resolution (Ares uses the project settings directly) and no change to effective
slicing config values.

## Known differences (2.5.5)

Two extra-nozzle printer rows (case `e`, one nozzle more than the printer's
own `nozzle_diameter` count) stay outside the 66 compared rows:

- Bambu Lab H2D 0.4: Native CLI exits 0 and slices; Ares CLI and browser
  reject with `unsupported automatic filament grouping context`
  (`project_slice/gcode_emit/tool_ordering/filament_group/context.rs:399`),
  because the extra-nozzle tool ordering reaches the unported automatic
  filament-grouping context.
- Bambu Lab X1 Carbon 0.4 (browser): Native CLI exits 154 after writing G-code;
  Ares CLI matches it, but the browser `GuiProfileSliceRequest` returns
  `ToolpathOutsidePrintableArea` with no G-code.

