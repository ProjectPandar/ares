# Object, part and height range settings pages (OrcaSlicer 2.5.5)

This port covers the model settings tabs from `src/slic3r/GUI/Tab.cpp`,
`GUI_ObjectSettings.cpp`, `GUI_ObjectLayers.cpp` and `GUI_ObjectList.cpp`, matching the
**OrcaSlicer v2.5.5** source at `src/slic3r/GUI/Tab.cpp:3786-4081, 4336-4399`,
`GUI_ObjectSettings.cpp:203-310`, `GUI_ObjectLayers.cpp:110-219, 454-475`,
`GUI_ObjectList.cpp:1321-1396, 3458-3626, 4713-5014`, `PrintConfig.hpp:1293-1662`,
`Preset.cpp:1165-1504`, and the shared rule engine from `ConfigManipulation.cpp` /
`Tab.cpp:2113-2673` already ported by TODO 665.

## Data and API boundary

- `ares-core::options::object_accepts`, `part_accepts`, `layer_range_accepts` derive each tab's
  keys from `PrintObjectConfig` / `PrintRegionConfig` and `Preset::print_options`
  (`TabPrintModel::has_key`, `Tab.cpp:3967-3970`). No layouts or key lists are copied in web.
- Object configs use the existing `Project::set_object_option` / `reset_object_options` /
  `object_options` (`project/domain/object_config.rs`, `TabPrintModel::on_value_change` and
  `reset_model_config`).
- Part configs use the new `Project::set_volume_option` / `reset_volume_options` /
  `volume_options` (`project/domain/volume_config.rs`, `TabPrintPart`, `Tab.cpp:4350-4360`):
  region keys only (no `extruder`, no object keys, no `layer_height`), stored in the existing
  `RegionOptionOverrides` / `other_options` so saved part metadata and slice region resolution use
  the same fields. `PlaterEdits.volume_config` replays them on the source before slicing.
- Height range configs use the 1a `set_layer_range_option` / `reset_layer_range_options`
  (`project/domain/layer_ranges.rs`, `TabPrintLayer`, `Tab.cpp:4362-4381`).
- `ares-wasm` exposes `setVolumeOption`, `resetVolumeOptions`, `optionScopes`, and carries
  `options` on scene/layout volumes. `optionScopes` is the object/part/heightRange key membership
  computed in core. `PlaterSession` layout/scene already carry object options,
  `layerConfigRanges` and now volume options.

## Web pages

`SettingsPages` / `OptionField` and the shared `useFieldRules` / `ConfigRulesDialog` in
`web/app/src/sidebar/fieldRules.tsx` render all three tabs. `modelTarget.ts` resolves the selected
object, part or range:

- Object: `TabPrintObject` keys (`object_accepts`), variant slot from the extruder switch.
- Part: `TabPrintPart` keys (`part_accepts`) on the selected volume; parent object overrides are
  inherited as the page's base values.
- Height range: `TabPrintLayer` keys (`layer_height` + part keys) on the selected range; the
  parent object effective values are inherited.

Model pages use the print tab's `ExtruderSwitch` / `useExtruderSwitch` (`Tab.cpp:8937-9363`).
Edits store the key even when its value equals the inherited one (`Tab.cpp:4026` `bool set =
true`): only the back-to-system arrow erases a key. Edited indicators (arrow, colour and
`Overridden`) come from the keys the target holds (`m_all_keys`); for nullable vectors each
non-`nil` slot is a held `key#i` (`variant_keys`, `Tab.cpp:3833-3848`). Editing one slot stores
the target's own vector resized to the tab value, or a `nil` vector of that size, with only the
edited slot set (`Tab.cpp:4056-4066`); reverting one slot sets it to `nil` and erases the key only
when all slots are `nil` (`:4034-4048`). Part and range inheritance merges the object's nullable
vector slot by slot over the global vector instead of replacing the whole key.

`PlaterSession::plate_rule_values` copies the current plate's `plate_keys` (`Tab.cpp:148,
3853-3856`: `curr_bed_type`, `skirt_start_angle`, the two sequence/choice pairs, `print_sequence`
and `spiral_mode`) into the model tab's base values; `Scene` and `PlaterLayout` carry them as
`plateRuleValues`. Object overrides apply above them, and the rules' `bedType` fact reads the
effective `curr_bed_type`.

`TabPrintModel::build` (`Tab.cpp:3795-3822`) prepends the Frequent page and removes options/groups
not in the tab's key set. Web filters `processLayout.ts` with the core scopes and prepends the same
Frequent rows (object: `layer_height`, `sparse_infill_density`, `wall_loops`, `enable_support`;
part: `sparse_infill_density`, `wall_loops`; range: those plus `layer_height`). The legacy
`enable_support` object control keeps its checkbox name and Reset button.

Field edits call `notifyRuleEdit(key)` before changing the target, take one
`Change Option <key>` snapshot, write the target through the core setter and apply the returned
layout. Rule corrections returned by core `configRules` use the page's `RuleChangeWriter`, which
writes to the same target **without a second snapshot**, so dialog corrections are inside the
field edit's undo step (`Tab.cpp:4022-4023`). Reset Options takes one `Reset Options` snapshot and
erases the target's keys (`Tab.cpp:3955`). Rule evaluation uses the shared W39 hook/dialog; no rule
logic or key sets are duplicated in web.

## Included and deferred

Included: object/part/height-range settings pages, key filtering, rule dialogs/toggles/corrections,
undo steps, revert arrows, Reset Options, support checkbox compatibility, saved 3MF metadata and
slice edits for object/part/range options.

Deferred to later slices:
- Object/Part Parameter Table (`GUI_ObjectTable.cpp`, `GUI_ObjectTableSettings.cpp`, slice 4),
  including side panel and table undo boundaries.
- Multi-selection mixed values (`TabPrintModel::update_model_config` `m_null_keys`,
  `GUI_ObjectSettings.cpp:214-276`); this port handles one object, volume or range at a time.
- Legacy `GUI_ObjectSettings.cpp` extra-column “Delete Option” (compiled out by
  `NEW_OBJECT_SETTING=1` in 2.5.5), copy/paste process settings menus, and the first-use
  “Edit Process Settings” tip (also omitted in 1a).
- The 2.5.5 `Tab.cpp:4168, 4196` snapshots belong to `TabPrintPlate`; plate settings are outside
  this object/part/range slice.

## 2.5.0 differences

`GUI_ObjectLayers.cpp`, `GUI_ObjectSettings.cpp` and `GUI_ObjectTable*.cpp` are unchanged between
v2.5.0 and v2.5.5. `Tab.cpp` in v2.5.5 adds the nil guard at `4012-4013` for
`TabPrintModel::on_value_change` (a missing option no longer dereferences null). The 2.5.5
`PrintObjectConfig` owns `small_support_perimeter_speed` / `small_support_perimeter_threshold`
(moved from `PrintRegionConfig`; `PrintConfig.hpp:1355-1356` in v2.5.5), so they are object keys
and excluded from part/range scopes; v2.5.0 places them on the part/range tab. Other 2.5.5 key
sets used by this port are derived from the v2.5.5 `PrintConfig.hpp` / `Preset.cpp` pin; the 1a
probe test records the exact key sets.

## Tests

- `web/e2e/modelSettingsPages.spec.ts`: object layer-height rule dialog/Adjust inside one undo
  step, saved object metadata and undo; part key filter, edit, undo, Reset Options and saved part
  metadata; height-range layer-height rule, undo and saved `layer_config_ranges.xml`; equal
  inherited edit stays stored/marked and reverts; nozzle vector slot stores `nil` elsewhere and
  reverts slot/key; part inherits the object vector slot by slot; plate spiral reaches the object
  page rules.
- `crates/ares-core/tests/model_settings_pages.rs`: object/part/range setters keep equal values
  and partial-`nil` vectors in saved XML; `plate_rule_values` returns the current plate's keys.
- `runner/config_block_roundtrip/nullable_vectors/overlays.rs`: a saved H2D project with a
  partial-`nil` object vector matches the v2.5.5 command line for both nozzles.
- Existing object tests remain green: `objectSupport.spec.ts` (checkbox/Reset compatibility),
  `objectFrequentSettings.spec.ts` (Frequent fields, revert, undo, reset, save/slice) and the
  object warning-jump specs.
- 1a's real-source probe (`tools/chain-probe/layer-ranges*`) and
  `layer_ranges_keys.rs` / `layer_ranges*.rs` cover the shared key scopes and range editing.
