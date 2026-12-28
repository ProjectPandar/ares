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
- Filament deletion renumbers the global support keys (`Plater.cpp:21488-21500`) and the
  object support keys (`GUI_ObjectList.cpp:770-845`): the deleted slot's reference is erased
  (global defaults to 0; object inherits) and later slots shift down by one.
- Three dependency rules in `ConfigManipulation.cpp`: `support_interface_not_for_body` is shown
  only when interface filament is non-zero and support filament is zero (`:1245`);
  `support_interface_filament` is editable only with support/raft and interface layers
  (`:1101-1104`); `support_filament` is editable only with support/raft or skirt (`:1131`).

## Ares destination

- `web/app/src/sidebar/dynamicFilamentList.ts` owns the pure list construction, physical/full
  membership, selection mapping, value reset, post-deletion remapping, and the three
  visibility/editable predicates. It is usable from every settings surface and from unit
  tests without React.
- `web/app/src/sidebar/FilamentMenu.tsx` extracts the existing popover swatch list behavior
  from `FilamentCell.tsx` (focus, arrow/Home/End/Escape navigation, menu radio semantics,
  viewport placement) and is reused by both `FilamentCell` and the dynamic option selector.
- `web/app/src/sidebar/OptionField.tsx` renders the nine keys as a read-only selector
  (Default + entries with colour swatch number and type), writing the selected integer
  through the existing override/object writer. `disabled` is distinct from read-only tab
  mode so dependency locks disable only the control.
- `SettingsPages.tsx` and `ObjectSupportSettings.tsx` apply the three visibility/editable
  rules from effective values, so global process, object and future part/height-range pages
  using `OptionField` share the same behavior.
- `state/filamentAssignment.ts` reconciles process overrides/drafts after slot edits:
  support deletion renumbering and invalid/mixed resetting; `ProcessSettings.tsx` also
  normalizes stale overrides when slot counts or mixed flags change after preset changes.
  Overrides remain the source of truth for saved projects and slices, including fallback
  project values.

## Included

1. The nine dynamic lists on every page where the fields appear (global process settings,
   object settings and any part/height-range settings using `OptionField`).
2. Read-only selection; entries show a colour swatch with number and filament type; Default
   plus physical/full membership; keyboard and screen-reader usable; fits 320 px.
3. Values stay bound to slots across add/delete/replace/preset changes; deletion renumbers
   support selectors; invalid or physical-mixed values reset as upstream.
4. The three visibility/editable rules, with property/browser coverage and slice parity with
   the official OrcaSlicer run for a changed support interface selection.

## Deferred

All other rules of `toggle_print_fff_options` / `update_print_fff_config` (TODO 665) and
`printhost_port`.

## Verification

- Unit tests for list membership, mapping, reset/removal rules, visibility/editable
  predicates and override reconciliation.
- Browser test: two-filament project, choose filament 2 for base and interface through the
  popup list, slice and compare against the Native run of the same settings; mixed slot is
  offered for feature walls but not support selectors; deleting filament 2 resets values as
  upstream; saved project stores the selected numbers and reopens with them; open list
  screenshot at desktop and 320 px width checks.
- Existing settings and object support browser tests pass after updating the settings oracle
  for the new control kind and hidden dependency fields.
