# Filament preset dependencies

Source boundary: OrcaSlicer 2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`), paths relative
to `src/`. This records the "Dependencies" page of a filament preset before the page widget
and its dialog are built.

## Page and widget

- `TabFilament::build` adds the page "Dependencies" (`slic3r/GUI/Tab.cpp:5127-5145`):
  - group "Compatible printers" (`param_dependencies_printers`): the custom
    `compatible_printers` widget followed by the full-width
    `compatible_printers_condition` option.
  - group "Compatible process profiles" (`param_dependencies_presets`): the custom
    `compatible_prints` widget followed by the full-width `compatible_prints_condition`
    option.
- `Tab::compatible_widget_create` (`Tab.cpp:8593-8720`) builds one row:
  - a check box with title "All" and a button labelled `Set …` (`_("Set") + " " + dots`);
  - initial state from the option (`:8649-8656`): `All` is checked and `Set …` is disabled
    when `compatible_printers` / `compatible_prints` is empty; a non-empty list unchecks
    `All` and enables `Set …`.
- Toggling the check box or its "All" label (`:8614-8646`):
  - turning `All` on sets the list option to an empty list through `load_key_value`
    (`:8619`), disables `Set …`, and enables the condition field through
    `toggle_compatible_condition` (`:8586-8591`), whose reason is "Select \"All\" to edit
    the compatibility condition instead of using an explicit profile list." The field is
    toggled by `Tab::toggle_option` (`:1984-1993`).
  - turning `All` off keeps the current list (it does not clear or open the dialog),
    enables `Set …`, and disables the condition field. The condition can only be edited
    while `All` is on; an explicit list takes precedence over the condition
    (`Preset.cpp:936-950` and `:888-902`).
  - `update_changed_ui()` runs after either toggle.
- `Tab::compatible_widget_reload` (`Tab.cpp:9566-9577`) recomputes the same state from
  the option: `has_any = !list.empty()`, `Set …` enabled iff `has_any`, `All` checked iff
  `!has_any`, condition enabled iff `!has_any`. It runs after loading a preset
  (`TabFilament::reload_config`, `:5160-5161`) and whenever the list option changes
  (`Tab::on_value_change`, `:2194-2197`).

## Set … dialog

- Clicking `Set …` (`Tab.cpp:8658-8720`) opens `MultiChoiceDialog`:
  - The entries are the non-default presets of the depending collection, in collection
    order (`PresetCollection::size()` / `preset(idx)`):
    - for `compatible_printers`: `Preset::TYPE_PRINTER`, keeping only presets whose
      `printer_technology()` equals the edited printer's technology (`:8663-8682`);
    - for `compatible_prints`: `prints` for FFF or `sla_prints` for SLA, all non-default
      entries (`:8665-8677`).
    - `!preset.is_default` is the only filter (`:8672`); project/external presets are not
      filtered out in this loop (the commented BBS line mentions `is_external`). The list
      is not limited to installed/visible printers; it is the collection's loaded order.
  - Title is "Compatible printers" or "Compatible process profiles"; the message/label is
    "Select printers" or "Select profiles" (`:8683-8690`).
  - `MultiChoiceDialog` (`slic3r/GUI/MultiChoiceDialog.cpp:20-56`) shows that message, a
    `CheckList`, and OK/Cancel buttons (`DialogButtons`, `:44-49`). The dialog size is
    360x480 DIPs (`Tab.cpp:8703`).
  - `CheckList` (`slic3r/GUI/Widgets/CheckList.cpp:20-160`) is a searchable check-box list:
    the filter bar has a search box ("Type to filter..."), clickable "All" and "None"
    links (`:52-63`) that call `SelectAll(true/false)` (`:146-150`), and a filter menu
    button; rows are one check box per choice (`:99-110`). Its info strings are
    "No selected items...", "All items selected...", "No matching items..." (`:90-92`).
  - Current values tick the matching entries by name (`Tab.cpp:8694-8701`).
  - On OK (`:8707-8719`): collect the ticked indices; if the count equals the number of
    choices, the new list is empty; otherwise the list is the ticked preset names in
    choice order. Therefore both "all ticked" and "none ticked" store an empty list and
    make `All` checked with `Set …` disabled (`:8711-8716`). Cancel closes without
    calling `load_key_value`. `load_key_value` writes the list, updates compatibility and
    the dirty UI, then `update_changed_ui()` runs.

## What a change does to the rest

- `Tab::load_key_value` (`Tab.cpp:2045-2060`) writes the option and, for
  `compatible_printers` or `compatible_prints`, calls
  `PresetBundle::update_compatible(PresetSelectCompatibleType::Never)` (`:2051-2054`).
  `update_compatible` (`libslic3r/PresetBundle.cpp:9051-9225`) runs
  `PresetCollection::update_compatible_internal` for prints and filaments
  (`libslic3r/Preset.cpp:4073-4118`), recomputing every non-default preset's
  `is_compatible` flag against the active printer and print (filaments also against the
  active print; the conditions are evaluated in `Preset.cpp:888-902` and `:936-950`).
- With `Never`, `update_compatible_internal` never clears `m_idx_selected` for an
  incompatible edited preset (`Preset.cpp:4095-4105`), and the wrapper only selects a
  replacement when `update_compatible_internal` returned `-1` (`libslic3r/Preset.hpp:881-891`).
  The edited preset therefore stays selected even when it no longer fits the active
  printer or process; its `is_compatible` flag becomes false.
- The sidebar's filament box does not show an incompatible selected preset with a red
  flag: an incompatible preset goes into `uncompatible_presets` and is omitted from the
  list (`PresetComboBoxes.cpp:1290-1294`, `:1505-1507`); when nothing in the list is
  selected, `update_selection()` falls back to entry 1 (`:237-240`). In the original
  window this is a display defect: `original-set.png` reads "PLA Matte" while the slot
  still holds "Bambu PLA Basic @BBL X1C". Ares deliberately differs: the box of such a
  slot has no text (the opened-project rule, TODO 754 case f); the slot keeps its filament
  and saving writes the unchanged `filament_settings_id` and the chosen
  `compatible_printers`.
- Saving (`Tab::save_preset`, `Tab.cpp:8267-8360`) calls
  `PresetCollection::save_current_preset` and then `update_compatible(Never)`, keeping
  the slot's filament (`filament_presets` is not touched; `:8345-8350`). For a new filament preset made from
  a system preset (`made_afresh && edited_preset.is_system`) whose `compatible_printers`
  is empty, saving first inserts the current printer's base name (`:8320-8327`). Thus
  "All" on a new system-derived filament preset does not write an empty list; it writes
  the current printer name. The saved JSON is the preset config diff against its parent
  (`Preset::save`, `libslic3r/Preset.cpp:790-838`); `compatible_printers`,
  `compatible_prints` and their conditions are in the filament option list
  (`Preset.cpp:1540,1672-1695`), and normalization skips resizing those two list keys
  (`Preset.cpp:560`). An explicit list therefore appears in the saved preset file when it
  differs from the parent; an empty list is `All`.

## Current page and core

- `web/app/src/sidebar/presetLayout.ts:698-730` already places the two widget rows
  (`compatible_printers`, `compatible_prints`, `kind: "widget"`) and the two condition
  option rows on the "Dependencies" page. `SettingsPages.tsx:192` renders every `widget`
  row read-only through `OptionField`. `presetValueText.ts:108,206` already formats an
  empty list as "All" and a non-empty list as newline-separated names. There is no
  dependency widget, dialog, or condition enable rule in the page yet.
- Core already offers:
  - `filter_compatible_presets` (`crates/ares-core/src/profiles/compatible.rs:78-85`) and
    `PresetCatalogHandle::filter_compatible` (`profiles/catalog/handle.rs:54-60`), which
    return the compatible process/filament names and expression diagnostics; the
    compatibility rules live in `profiles/compatible/checks.rs:54-77` and the inherited
    list/condition getters in `profiles/inheritance.rs:90-102`.
  - `PresetCatalogHandle::compatible_print` (`handle.rs:68-74`),
    `select_compatible_filaments` (`handle.rs:85-97`), and the installed-filament filter
    (`handle.rs:78-80`).
  - `PresetCatalogHandle::printers` (`handle.rs:12-33`) returns selectable printers in
    collection order, but only those passing `is_visible_printer` (installed/appconfig
    visibility), and `SelectablePrinter` has no `printer_technology` field.
  - `Catalog::selectable_positions` (`profiles/catalog/chain.rs:187-199`) preserves
    collection load order and is crate-private; no public handle method lists all
    dependency candidates for a kind.
  - Filament preset fields and defaults: `FilamentPresetSourceOptions`
    (`options/filament_options/preset_source.rs:5-12`) carries the two lists and two
    conditions; the option definitions are in `options/registry/definitions/table/early.rs:91-94`.
  - Saving: `preset_save_as_with_options` (`profiles/project_selection/preset_save.rs:215-225`)
    already implements the new-system-filament current-printer insertion, and its diff
    path (`:233-252`) writes changed compatible keys; the web save call passes
    `active_printer` (`web/app/src/sidebar/SaveFilamentDialog.tsx:123`,
    `web/app/src/state/presetCatalog.ts:185-205`).
- Gap for the next slice:
  1. No catalog API returns the dependency choices: every non-default preset of a kind,
     in collection order, with printers filtered to the active printer's technology.
     `printers()` is visibility-filtered and lacks technology; process/filament
     candidates have no public list method, and `selectable_positions` is private and
     includes defaults.
  2. Core compatibility predicates exist (`filter_compatible_presets` /
     `compatible_print`); Ares exposes `PresetCatalogHandle::preset_compatible` as one
     boolean for the page's post-save fit check. The page keeps the edited preset
     selected; the sidebar box has no text for it through the opened-project rule above.

## Verification to write

- Core test first: dependency choices for a catalog with multiple vendors and both
  technologies, in collection order, excluding defaults, filtering printers by
  technology; plus the save path when an explicit `compatible_printers` list is written
  and when a new system-derived filament with `All` gets the active printer name.
- Browser test: open a filament preset, set two printers through the dependency dialog
  (the "Set …" dialog's title, label, All/None links, OK/Cancel), save as a user preset,
  verify the exported preset has the `compatible_printers` list as the original does,
  reopen the Dependencies page and return to `All`; verify the condition field is
  disabled while a list is set and enabled with `All`. Phone viewport: dialog list and
  buttons at least 44 px high.


## Pictures beside the 2.5.5 window

The window pictures are `~/ares-evidence/w41/todo816/original-dependencies.png` and
`original-dialog.png`; the Ares pictures, light theme at the original 1360x900 width, are
`ares-dependencies.png` and `ares-dialog.png` in the same folder.

- Page pair (`original-dependencies.png` / `ares-dependencies.png`): both show the
  "Dependencies" page with "Compatible printers" and "Compatible process profiles", the
  row labels "Select printers" / "Select profiles", the "All" checkbox, the "Set …" button
  and the disabled condition fields.
- Dialog pair (`original-dialog.png` / `ares-dialog.png`): both show the "Compatible
  printers" dialog with "Select printers", the focused "Type to filter..." box, the
  All/None links, the filter button and the printer checkbox list with OK and Cancel.
