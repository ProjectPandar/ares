# Object/Part Parameter Table (OrcaSlicer 2.5.5)

This port covers the modal Parameter Table from OrcaSlicer v2.5.5
(`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`). Upstream boundaries:

- `src/slic3r/GUI/GUI_ObjectTable.cpp` / `GUI_ObjectTable.hpp`:
  `ObjectTablePanel::load_data` (row construction, widths, choices),
  `ObjectGridTable::init_cols` (`:1876-1979`), `construct_object_configs`
  (`:1981-2110`), `SetValue` / `update_value_to_config` / `update_filament_to_config`
  (`:1467-1790`), `OnCellLeftClick` reset icons (`:2553-2612`),
  `OnCellValueChanged` (`:2675-2720`), `reload_object_data` /
  `reload_part_data` (`:2115-2255`), `ObjectGrid::OnKeyDown` / `paste_data`
  (`:932-1170`), `sort_by_default` / `sort_by_col` / `sort_row_data`
  (`:2360-2545`), and `ObjectTableDialog::Popup` (`:3444-3452`).
- `src/slic3r/GUI/GUI_ObjectTableSettings.cpp` / `.hpp`:
  `update_settings_list` (`:78-348`), per-option reset button (`:168-235`),
  `update_config_values` (`:410-504`), `ValueChanged` (`:520-536`), and the
  `ConfigManipulation` calls.
- `src/slic3r/GUI/GUI_Factories.cpp`: `SettingsFactory::OBJECT_CATEGORY_SETTINGS`
  (`:105-131`), `PART_CATEGORY_SETTINGS` (`:133-201`), `get_visible_options`
  (`:222-268`), `get_all_visible_options` (`:270-297`), and the object/part
  menu item `MenuFactory::append_menu_item_per_object_settings` (`:2549-2566`).
- `src/slic3r/GUI/ParamsPanel.cpp:316-318`: the table button
  **View all object's settings**; `Plater.cpp:24234-24250`: the
  **Not available** multi-extruder refusal and `PopupObjectTableBySelection`.
- `src/libslic3r/Model.hpp`: `ModelObject::config`, `ModelVolume::config`,
  `ModelObject::name`, `ModelVolume::name`, and `ModelInstance::printable`.

## Core and wasm boundary

`crates/ares-core/src/options/object_table.rs` owns the 16 visible columns
(`init_cols` without the two zero-width reset columns) and the
`SettingsFactory` category lists with their labels and priorities in
`options/object_table/categories.rs`. No option-key or category list lives in
TypeScript.

`crates/ares-core/src/plater/object_table.rs` (with `snapshot`, `edit`, `paste`,
`values`) owns:

- `PlaterSession::object_table(sort)` — rows in model order (object rows, plus
  part rows only when an object has more than one volume), effective values
  from the edited print preset -> object config -> part config, `ori_*`
  origins, filament choices, and the default/name/filament/plate sorting. Part
  rows have empty read-only cells in the object-only columns (Printable, Plate,
  Layer height, Support, Brim and their reset icons).
- `object_table_edit_cell`, `object_table_apply`, `object_table_reset`,
  `object_table_paste_plan`, `object_table_paste`, `object_table_side_panel`
  and the JSON `object_table_request` used by `ares-wasm`.
- `project/domain/object_table.rs` owns the two model effects not covered by
  the typed tab setters: volume/object names and the table's filament rules
  (object filament always stored; parts holding the same slot lose the
  override; a part stores a slot different from its object, and erases it when
  equal). Part and range config edits use the existing `set_volume_option` /
  `set_object_option` typed setters and `config_edits`, so save, undo and slice
  read the same project state.
- Config cell edits compare with the inherited value and erase equal keys;
  object filament is always stored. An object category edit reloads the
  category's part columns and erases equal part overrides, as
  `reload_cell_data` / `reload_part_data` do.
- `ObjectTableSidePanel` returns the `SettingsFactory` category list for a
  selected cell's category, or for `All`/missing categories the modified
  entries of `get_all_visible_options`; its inherited and override maps are the
  raw print-option tokens used by the rule runner.

`ares-wasm/src/plater/object_table.rs` exports `objectTable`,
`objectTableSidePanel`, `objectTableRequest` and `objectTablePastePlan`; the
JS package adds `PlaterObjectTableMethods` and the `objectTable` request kinds.

## Web dialog

`web/app/src/shell/ObjectTableDialog.tsx` renders the modal **Object/Part
Settings** dialog (same title, object/part menu entry **Edit in Parameter
Table**, and ParamsPanel button **View all object's settings**). It uses the
shared W39 `RuleRunner`/`ConfigRulesDialog` edit function for every config
edit: grid cells, paste cells, reset icons and side-panel fields all call
`editOption` with kind `object` or `part`; the edited value and corrections are
written through `objectTableEdit` (`op: "apply"`), so `check_layer_height` and
the other follow-up questions run regardless of which row or side-panel
category is shown. Side-panel fields reuse `OptionField`.

## Decisions and deliberate differences

1. **Undo:** every committed change (cell, paste, reset icon, side-panel field)
   takes one `Change Option <key>` snapshot; a paste into several rows is one
   snapshot. Original grid cell/paste/reset edits took no snapshot, so a later
   undo would silently include them; this port gives each committed change its
   own step.
2. **Stored as differences:** a value equal to the inherited one erases the
   target key; the object filament is always stored. A part filament equal to
   the object's effective slot erases the part override. The original stores a
   float cell as a `(float)` cast of the entered value and so can keep an
   override that looks equal; Ares compares the typed value and removes an
   equal override.
3. **Copy/paste:** one cell only, same column only, with the original warning
   texts (`One cell can only be copied to one or more cells in the same
   column.` and `Copying multiple cells is not supported.`). A value copied
   inside the table wins over the system clipboard; without system clipboard
   permission the inner copy/paste still works.
4. **Columns:** the zero-width `printable_reset` and `extruder_reset` columns
   are omitted. The visible reset icon beside Outer wall speed resets
   `outer_wall_speed` (original column key `inner_wall_speed_reset`).
5. **Part rows:** object-only columns are empty and read-only.
6. **Rules:** all config edits go through the W39 `editOption` with kind
   `object` or `part`, including `check_layer_height`; the original grid only
   ran rules when the side panel's current row/category matched and skipped
   `check_layer_height` for grid edits.
7. **Opening the table changes nothing:** original construction wrote
   `extruder=1` into objects missing it and erased equal part extruders; this
   port only displays filament 1 for a missing/zero slot. The open/close saved
   3MF is byte-identical (tested).
8. **Printable:** as original, sets the object flag and the first instance's
   `printable`; with several instances the other instances keep their flags.
   The saved `3D/3dmodel.model` item carries the first instance's printable
   attribute; the fixture comparison covers it.
9. **Numbers:** non-number text and values outside the option's bounds (and
   infill outside 0..100) are refused and the old value stays; the side
   panel's field limits apply.
10. **Same entries/refusal/lifecycle:** title **Object/Part Settings**, menu
    item **Edit in Parameter Table**, button **View all object's settings**,
    multi-extruder refusal title **Not available** and exact text
    `Currently, the object configuration form cannot be used with a
    multiple-extruder printer.`, Escape closes, dialog size is kept for the
    session.
11. **Sorting:** default sorts by plate (Outside last) then name; header clicks
    toggle Name, Filament (string comparison of the slot number) and Plate;
    part rows stay grouped after their object; other headers do nothing.
12. **Side panel reset:** the per-option reset icon erases the override and
    takes the same `Change Option <key>` step; it is enabled only while the
    option is overridden.

## Tests

- `crates/ares-core/tests/object_table.rs`: open/close byte identity, saved 3MF
  comparison against `tests/parity/object-table/printable_wall5_255.3mf` and
  `part_wall5_255.3mf` (saved by the original v2.5.5 window through
  `gui-probe`), diff storage/refusal/reset, object-part propagation, paste
  warnings and multi-row paste, sorting/row shape, side-panel fallback, and
  category-key membership of the `SettingsFactory` lists and grid columns.
- `web/e2e/parameterTable.spec.ts`: open/close leaves the saved project
  unchanged, object rule edit/Adjust/undo/reset, part edit and paste/copy
  warnings, internal clipboard precedence, and multi-extruder refusal.

Deferred: the separate Object/Part Parameter Table slice 4 multi-selection
mixed values, the old side-panel Reset All button (commented out in 2.5.5),
and the legacy `GUI_ObjectSettings.cpp` Delete Option path.
