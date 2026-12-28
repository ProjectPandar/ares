# Web dynamic filament lists and support selector rules

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), paths relative to `src/`:

- `DynamicFilamentList` (`slic3r/GUI/Plater.cpp:1319-1419`) builds a `Choice` popup list
  for the nine filament selector options. Entry 0 is "Default" (value 0); every included
  slot adds a colour swatch with the slot number and the filament preset's
  `filament_type` text. `slot_map` maps each displayed entry to its 1-based slot value.
  The physical list (`physical_only`) omits mixed slots.
- Registration (`Plater.cpp:2777-2785`): physical list for `support_filament`,
  `support_interface_filament`, `wipe_tower_filament`; full list for
  `outer_wall_filament_id`, `inner_wall_filament_id`, `sparse_infill_filament_id`,
  `internal_solid_filament_id`, `top_surface_filament_id`, `bottom_surface_filament_id`.
- `Choice::BUILD` (`Field.cpp:1525-1611`): a dynamic list is a read-only combo (`wxCB_READONLY`),
  so typing never changes the value; selection maps through `slot_map` and writes the int.
  `DynamicList::update`/`Sidebar::update_dynamic_filament_list` refresh every combo after
  filament slot changes and preset changes.
- Invalid value reset (`ConfigManipulation.cpp:635-665`): `reset_invalid_filament` runs on
  config updates. A value above the filament count resets to the project config value (or 0
  when absent); a mixed slot selected in a physical-only key resets to 0. Per-feature keys
  allow mixed slots.
- Filament deletion first rewrites only the plater's copy `p->config` (`Plater.cpp:21488-21500`),
  then `TabPrint::update` calls `update_print_fff_config`; `reset_invalid_filament`
  (`ConfigManipulation.cpp:645-663`) reads that copy only for a preset value above the new
  count, and `on_config_changed` copies the edited preset's value back over it. With `n`
  filaments after deletion and value `v` before it: `v <= n` stays (also if `v` is the deleted
  slot or a later one); `v > n`, `support_filament`/`support_interface_filament` become 0 if
  the last slot itself was deleted, else `v - 1`; `v > n`, `wipe_tower_filament` and
  `outer_wall_filament_id`/`inner_wall_filament_id`/`sparse_infill_filament_id` stay `v`
  (the list shows Default); `v > n`, `internal_solid_filament_id`/`top_surface_filament_id`/
  `bottom_surface_filament_id` become 0; and `v <= n` on a mixed slot for a physical key
  becomes 0. Merge is the same deletion rule with a replacement. Without a deletion a value
  above the count stays except the three uncopied keys become 0. During slicing and saving
  `PresetBundle.cpp:5799-5818` clamps the three physical keys to `0..n` and resets the six
  feature keys outside `0..n` to 0.
- The entry text is the **displayed** filament type from
  `DynamicPrintConfig::get_filament_type` (`PrintConfig.cpp:10696`), where support materials
  show `Sup.PLA`/`Sup.PA`. Ares already ports it in `options/filament_type.rs`
  (`filament_type_display`); it is exposed through `ares-wasm` and the worker rather than
  duplicated in TypeScript.
- Three dependency rules in `ConfigManipulation.cpp`: `support_interface_not_for_body` is shown
  only when interface filament is non-zero and support filament is zero (`:1245`);
  `support_interface_filament` is editable only with support/raft and interface layers
  (`:1101-1104`); `support_filament` is editable only with support/raft or skirt (`:1131`).

## Ares destination

- `web/app/src/sidebar/dynamicFilamentList.ts` owns the pure list construction, physical/full
  membership, selection mapping, the exact deletion/no-deletion reset table above, and the
  three visibility/editable predicates. It is usable from every settings surface and from
  unit tests without React. The chosen process preset's displayed values (the same map
  `ProcessSettings` shows) are the base for preset-draft reconciliation, stored in app state.
- `web/app/src/sidebar/FilamentMenu.tsx` extracts the existing popover swatch list behavior
  from `FilamentCell.tsx` (focus, arrow/Home/End/Escape navigation, menu radio semantics,
  viewport placement) and is reused by both `FilamentCell` and the dynamic option selector.
- `web/app/src/sidebar/OptionField.tsx` renders the nine keys as a read-only selector
  (Default + entries with colour swatch number and type), writing the selected integer
  through the existing override/object writer. `disabled` is distinct from read-only tab
  mode so dependency locks disable only the control.
- `SettingsPages.tsx` computes effective values once per page with `useMemo` and hands them
  down to groups/rows; `ObjectSupportSettings.tsx` uses the same three visibility/editable
  rules.
- `state/filamentAssignment.ts` reconciles process overrides/drafts after slot edits using the
  exact table; `ProcessSettings.tsx` stores the displayed preset values and normalizes
  overrides when slot counts or mixed flags change. Core ports the `full_fff_config` clamp
  (`profiles/full_fff_config.rs`) and applies it to GUI project slices as well, so browser
  slicing and saving use the clamped selector values.
- `options/filament_type.rs::filament_type_display` is exposed as
  `ares-wasm::filamentTypeDisplay`, forwarded by the worker (`ConfigMethods.filamentTypeDisplay`)
  and used by `filamentOptions` for every slot's displayed type; no TypeScript support-type
  table exists.

## Included

1. The nine dynamic lists on every page where the fields appear (global process settings,
   object settings and any part/height-range settings using `OptionField`).
2. Read-only selection; entries show a colour swatch with number and the core-derived
   displayed filament type (including Sup.PLA/Sup.PA); Default plus physical/full membership;
   keyboard and screen-reader usable; fits 320 px.
3. Values stay bound to slots across add/delete/replace/preset changes; the exact
   deletion/no-deletion table is covered by unit tests; preset drafts reconcile against the
   chosen preset's values; slicing and saving clamp selectors as `full_fff_config` does.
4. The three visibility/editable rules, with property/browser coverage and slice parity with
   the official OrcaSlicer run for a changed support interface selection.

## Deferred

All other rules of `toggle_print_fff_options` / `update_print_fff_config` (TODO 665) and
`printhost_port`.

## Verification

- Unit tests for list membership, mapping, reset/removal rules, visibility/editable
  predicates and override reconciliation.
- Browser tests: two-filament project, choose filament 2 for base and interface through the
  popup list, slice and compare against the Native run of the same settings; mixed slot is
  offered for feature walls but not support selectors; deleting filament 2 follows the
  deletion table; a chosen process preset keeps Default and nothing modified after deletion;
  support material displays Sup.PLA; one-filament slicing/saving clamps support_filament=2 to
  1 and feature selectors to 0; saved project stores the selected numbers and reopens with
  them; open list screenshot at desktop and 320 px width checks.
- Existing settings and object support browser tests pass after updating the settings oracle
  for the new control kind and hidden dependency fields.
