# Unsaved-changes and Compare-presets windows: 2.5.5 inventory and Ares status

Date: 2026-12-31. Branch: `w35/todo798-preset-diff-windows-1231` from `754f70e4c9`.
Original read completely: `OrcaSlicer/src/slic3r/GUI/UnsavedChangesDialog.cpp/.hpp` and the
callers in `Tab.cpp`, `GUI_App.cpp`, `Plater.cpp`, `MainFrame.cpp`, `ConfigWizard.cpp`,
`WebGuideDialog.cpp`, `ParamsPanel.cpp`, `ParamsDialog.cpp`, `Preferences.cpp`,
`ConfigValueFormatter.cpp`, `PresetBundle.cpp`, `Preset.cpp`, `Config.cpp`, `PrintConfig.cpp`.
Ares facts are from the code of the merged branch (`754f70e4c9`).

Pictures from the real OrcaSlicer 2.5.5 window (`gui-probe --orca 2.5.5`, display `:222`
for the first, `:227` for the second; run directories
`~/ares-evidence/w36/todo668/w35-798-shots2` and `w35-798-x1c2`):

![Transfer or discard changes dialog, OrcaSlicer 2.5.5](2026-12-31-unsaved-and-compare-windows-unsaved.png)

*The first window for a dirty process preset (`layer_height` 0.2 -> 0.25): action line,
Settings / Old Value / New Value table, wiki button, Transfer, Discard, Save. No
Remember checkbox on a preset-switch dialog.*

![Original 2.5.5 first window (left) and corrected Ares first window (right)](2026-12-31-unsaved-and-compare-windows-corrected.png)

![Number field edit (0.2 to 0.25) in the original first window (left) and Ares (right)](2027-01-02-unsaved-window-number-field-pair.png)

*Corrected first window after TODO 798 corrections: the wiki button is the round green
`toolbar_wiki` icon with no text, the table keeps the original text, and there is no extra
Cancel button.*

![Original 2.5.5 first window (left) and Ares light first window (right)](2026-12-31-unsaved-window-light.png)

![Original 2.5.5 first window (left) and Ares dark first window (right)](2026-12-31-unsaved-window-dark.png)

*First-window list layout: full-width fixed Settings / Old Value / New Value columns (50/25/25 %),
left-aligned rows indented by type, page, group and option, a fixed 240 px scrolling list,
and a 22 x 22 non-shrinking wiki button in both themes.*

![Compare presets dialog, OrcaSlicer 2.5.5](2026-12-31-unsaved-and-compare-windows-compare.png)

*Compare presets on an X1C project: the two preset boxes per type, the equal buttons,
"Show all presets (including incompatible)", and the empty tree because both sides are the
same preset. Selecting a different right preset fills the tree.*

Status values below: **same** = the same visible behaviour in Ares; **different** = Ares has
the feature but one or more observable parts differ; **missing** = no Ares implementation.
Native source citations use `OrcaSlicer/...`; Ares citations are relative to the repository
root.

---

## 1. Ways into the first window (UnsavedChangesDialog)

The dialog has three constructors (`UnsavedChangesDialog.cpp:869,884,898`):

1. `(caption, header, app_config_key, act_buttons)` — `check_and_save_current_preset_changes`
   and `check_and_keep_current_preset_changes`.
2. `(type, dependent_presets, new_selected_preset, no_transfer)` — preset switching through
   `Tab::may_discard_current_dirty_preset`.
3. `(caption, header, type, SyncExtruderParams)` — the multi-extruder / nozzle-variant copy
   dialog (`Tab::sync_excluder`).

### 1.1 Title, action line, and buttons: important native rule

- For constructor 1 the caller's `header` argument is **not displayed** for the normal
  table path. `update()` replaces `m_action_line` with:
  - `You have previously modified your settings.` plus, when a Transfer button exists,
    `You can discard the preset values you have modified, or choose to transfer the modified values to the new project`;
    otherwise `You can save or discard the preset values you have modified.`
  - See `UnsavedChangesDialog.cpp:1403-1466`. The caller `header` is only used by the sync
    dialog path (`build`, `:1267`).
- Window title for constructor 1 is `caption + ": unsaved changes"` (`:871`); constructor 2
  is `Transfer or discard changes` (`:901`); constructor 3 is `caption` (`:886`).
- Buttons are built in this order: Transfer (or Yes in the sync dialog), Discard (or No),
  Save (`:1160-1186`). There is **no Cancel button**; the window close box (`wxCAPTION |
  wxCLOSE_BOX`) returns `wxID_CANCEL` (`ShowModal`, `:915-930`).
- `TRANSFER` (1) and `KEEP` (2) are different bits. In constructor 1, `KEEP` produces the
  button labeled **Transfer** (`:1168-1169`). `SAVE` (4) produces **Save**. `DONT_SAVE` (8)
  changes the Discard label to **Don't save** (`:1182`); active callers in this version use
  **Discard** (the `dont_save_insted_of_discard` argument is false at every live caller).
- `Remember my choice.` is shown only when `REMEMBER_CHOISE` (0x10000) is set (`:1112-1118`).
  The wiki button (`toolbar_wiki`, tooltip `Wiki Guide\nhttps://www.orcaslicer.com/wiki/transfer_discard_changes`)
  is shown when `dependent_presets != nullptr` (`:1123-1131`), i.e. only for constructor 2.
  Button tooltips for Discard/Transfer/Save are also set only when `dependent_presets != nullptr`
  (`:1196-1220`); constructor 1 dialogs have no button tooltips.
- Caller `header` arguments that are passed but replaced by the generic action line:
  New project — `Some presets are modified.\nYou can keep the modified presets for the new
  project or discard them` when the project was saved in the first question, otherwise
  `Some presets are modified.\nYou can keep the modified presets for the new project, discard,
  or save changes as new presets.` (`Plater.cpp:16120-16125`); logout — the same
  `Some presets are modified.\nYou can keep the modified presets for the new project, discard,
  or save changes as new presets.` (`GUI_App.cpp:5523-5525`); closing application —
  `Closing Application while some presets are modified.` (`MainFrame.cpp:708`); load project
  and load G-code with settings — `Some presets are modified.` (`Plater.cpp:16214-16215`,
  `18245`); ConfigWizard — `A new vendor was installed and one of its printers will be
  activated` / plural `New vendors were installed and one of their printers will be
  activated`, `A new Printer was installed and it will be activated.`, `Some Printers were
  uninstalled.`, `A new filament was installed and it will be activated.`, `A new SLA
  material was installed and it will be activated.`, `Some filaments were uninstalled.`,
  `Custom printer was installed and it will be activated.` (`ConfigWizard.cpp:2451-2604`);
  GuideFrame — `The configuration package is changed in previous Config Guide`
  (`WebGuideDialog.cpp:1035-1041`).
- `check_and_save_current_preset_changes(caption, header, remember_choice=true, dont_save_insted_of_discard=false)`
  (`GUI_App.cpp:9358-9391`): bits `SAVE | (DONT_SAVE?) | (REMEMBER_CHOISE?)`.
- `check_and_keep_current_preset_changes(caption, header, action_buttons, postponed_apply_of_keeped_changes)`
  (`GUI_App.cpp:9410-9490`): passes the caller's bits through; `KEEP` adds the Transfer
  button; a non-null postponed pointer switches the transfer path to "cache only, apply
  after ConfigWizard closes".

### 1.2 Entry table

| Caller / trigger | Native window (title; displayed action line; buttons; remember) | Native effect of each button | Ares today (file:line) | Status |
|---|---|---|---|---|
| `Tab::select_preset` for the current preset dirty: process preset combo, process delete fallback, filament same-type switch, filament slot editor switch, physical-printer switch (`Tab.cpp:7604`, `7864-7938`; callers `Tab.cpp:314`, `PresetComboBoxes.cpp:871,1082`, `Plater.cpp:13071` etc.) | `Transfer or discard changes`; `You have changed some settings of preset "<edited>".` + either `You can save or discard the preset values you have modified, or choose to transfer the values you have modified to the new preset.` (when Transfer exists) or `...save or discard...`; buttons Transfer, Discard, Save; wiki icon; no Remember; no Cancel button | Transfer: selected rows with `#index` are cached into the target tab with `cache_config_diff`; the target preset is selected and `apply_config_from_cache` applies only those indices; Save: unticked rows are reverted in the edited preset and it is saved (name dialog if `!can_overwrite`); Discard: `discard_current_changes` and switch (`Tab.cpp:7864-7938`) | `web/app/src/state/presetSwitch.ts:55-113` builds section/header/actions (`transfer/discard/save` or `discard/save`), `web/app/src/state/unsavedChanges.ts:144-204` calls core `preset_transfer` (indexed `set_value`, `preset_transfer.rs:263-353`), `web/app/src/state/presets.ts:387-412,490-529`, `web/app/src/sidebar/Sidebar.tsx:45-70`; `web/app/src/shell/UnsavedChangesDialog.tsx:324-507` renders it | **same** (indexed transfer, wiki icon, `: unsaved changes` titles, no extra Cancel, tooltips) |
| Same `Tab::select_preset`, but `no_transfer` is true: printer tab own dirty preset; filament switch where `filament_type` differs (`Tab.cpp:7580-7604`); `force_no_transfer` callers (`Plater.cpp:6387`) | Same title; action line `...You can save or discard the preset values you have modified.` (no transfer sentence); buttons Discard, Save; wiki icon; no Transfer | Discard or Save as above; the preset switch proceeds | Filament type mismatch: `preset_transfer.rs:276-288` sets `transferable=false`, `presetSwitch.ts:75-80` gives `discard/save`; printer own dirty preset: **no prompt** — `presetSwitch.ts:222-285` only asks about `processDraft` and a filament draft, and `presets.ts:327` clears `printerDraft` when the printer changes | **same** (dirty printer preset asks Discard/Save; filament mismatch same; no extra Cancel) |
| `Tab::select_preset` on the print tab, dirty incompatible dependent filament/material (`Tab.cpp:7608-7630`, call `7619`) | `Transfer or discard changes`; action line names the **dependent** preset (`You have changed some settings of preset "<filament/material>"...transfer...`); buttons Transfer, Discard, Save when the target process exists and technology matches; no Remember; wiki icon | Transfer caches selected indexed rows of the dependent tab, then the new process selects a compatible filament/material and applies the cache; Save saves the dependent preset; Discard drops it; Cancel keeps the process selection and edits | `web/app/src/state/presetSwitch.ts:142-204`; asks process first, then `confirmProcessDependentLeave`; calls `askPresetLeave("filament"...)` with `switch: "process"` and destination chosen by `targetFilamentAfter`; core `preset_transfer.rs:263-353`; save via `unsavedProject.ts:59-98` / `presetSwitch.ts:81-95` | **same** (compatibility checked before asking; Cancel keeps edits; no extra Cancel) |
| `Tab::select_preset` on the printer tab, dirty incompatible dependent process or filament (`Tab.cpp:7631-7681`, call `7664`) | `Transfer or discard changes`; action line names the dependent preset; Transfer is present only when old and new printer technologies match (`:1158-1166`); buttons Transfer, Discard, Save; no Remember; wiki icon; if the printer `printer_extruder_variant` lists differ, `no_transfer_variant=true` | If Transfer and variant lists differ: warning `Use Modified Value` / `Switching to a printer with different extruder types or numbers will discard or reset changes to extruder or multi-nozzle-related parameters.`; selected options containing `#` whose base is absent from the target tab's `m_options_list` are cleared; remaining selected indexed options are cached and applied after the printer switch selects compatible presets; Save/Discard as above (`Tab.cpp:7664-7680`, `7899-7938`) | `presetSwitch.ts:222-285` (process and filament drafts), `presetSwitch.ts:169-204` for process-dependent filament; `preset_transfer.rs:289-331` detects variant-list change and drops every selected `#` row whose base is not a whole-list key (`PresetConfig::whole_list`, `config.rs:73-83`); notice `unsavedChanges.ts:199-201` | **different** (asks compatible targets too; variant drop uses whole-list registry) |
| `Plater::new_project` second question (`Plater.cpp:16112-16136`) through `check_and_keep_current_preset_changes` | Title `Creating a new project: unsaved changes`; displayed line `You have previously modified your settings.` + transfer sentence (Transfer exists); buttons Transfer, Discard and, only when the project was not saved in the first question, Save; Remember visible; no tooltips/wiki | Transfer: if not all rows ticked, `#index` is stripped and whole selected values are cached into each tab (`cache_extruder_cnt` for printer); the new project resets and `apply_keeped_preset_modifications` applies the cache; if all rows are ticked nothing is cached and the dirty presets stay selected; Save saves dirty presets (SavePresetDialog only for `!can_overwrite`) and resets; Discard resets dirty presets; Cancel cancels the new project (`GUI_App.cpp:9410-9490`, `Plater.cpp:16158-16166,10941-10944`) | `web/app/src/state/projectClose.ts:59-64` -> `unsavedProject.ts:100-141`; prompt from core `preset_transfer.rs:421-468` (`NewProject`: Transfer/Discard, Save only if `!project_saved`, remember=true); Transfer via `keepSections` + `preset_keep_config` (`preset_transfer.rs:515-...`); Save via `saveSections`; Discard via `clearPresetDrafts` | **same except extra Cancel** (title `: unsaved changes`) |
| `Plater::load_project` and `Plater::load_gcode` with embedded settings, second question (`Plater.cpp:16212-16223`, `18236-18249`) through `check_and_save_current_preset_changes` | Title `Load project: unsaved changes`; displayed line `You have previously modified your settings.\nYou can save or discard the preset values you have modified.`; buttons Discard, Save; Remember visible; no Transfer; no tooltips/wiki | Save saves the ticked changes of every dirty preset (SavePresetDialog for non-overwritable types), calls `load_current_presets(false)` and exports selections; Discard leaves the caller to reset/load; Cancel cancels the load; if the project was just saved in the first question the preset question is skipped (`GUI_App.cpp:9358-9391`, `Plater.cpp:16212-16223`) | `projectClose.ts:66-70` -> `unsavedProject.ts:100-141`; core prompt `OpenProject` returns `None` when `project_saved`, else Discard/Save + remember (`preset_transfer.rs:433-455`) | **same except extra Cancel** (title `: unsaved changes`) |
| `MainFrame` close window (`MainFrame.cpp:691-735`) through `check_and_save_current_preset_changes` | Title `Closing application: unsaved changes`; displayed line `You have previously modified your settings.\nYou can save or discard the preset values you have modified.`; buttons Discard, Save; Remember visible; no Transfer | Save saves the ticked changes and loads presets; Discard/close lets the app exit; Cancel vetoes the close; the first project-save question uses `save_project_choise` (`Plater.cpp:19265-19305`) | Only `web/app/src/shell/Shell.tsx:96-104` (`beforeunload` while the project is dirty). No preset dialog; `projectClose.ts:18-41` handles the project question only for new/open/recent | **missing** |
| `GUI_App::request_user_logout` (`GUI_App.cpp:5521-5526`) through `check_and_keep_current_preset_changes` with `KEEP|SAVE` and a non-null postponed pointer | Title `User logged out: unsaved changes`; displayed generic line with Transfer sentence; buttons Transfer, Discard, Save; no Remember; wiki absent (constructor 1) | Because the postponed pointer is non-null, `is_called_from_configwizard=true`: Transfer caches selected whole values without discarding and sets the postponed flag; Save saves selected presets; Discard resets; the logout caller ignores the postponed flag afterwards (`GUI_App.cpp:9413,9460-9484`) | No logout/cloud preset flow in `web/app/src`; no call to `project_preset_prompt("close"...)` outside `unsavedProject.ts` | **missing (out of scope)** |
| ConfigWizard `apply_config` (`ConfigWizard.cpp:2376-2482,2535-2604`) and GuideFrame (`WebGuideDialog.cpp:1005-1042`) through `check_and_keep_current_preset_changes` with `KEEP|SAVE` and postponed pointer | Captions `Configuration is edited in ConfigWizard` / `Configuration package changed`; title becomes `caption: unsaved changes`; displayed generic Transfer line; buttons Transfer, Discard, Save; no Remember; caller `header` strings (vendor/printer/filament installed/uninstalled, custom printer, package changed) are passed but overwritten by `update()` | Transfer caches selected whole values (stripping `#index`) and sets `apply_keeped_changes=true`; after wizard closes `apply_keeped_preset_modifications()` applies them; Save/Discard as above; Cancel returns false and cancels the wizard apply (`ConfigWizard.cpp:2810-2815`, `WebGuideDialog.cpp:1240-1246`) | No ConfigWizard/GuideFrame code in `web/app/src` | **same** (Printer Selection/Filament Selection ask before applying; Transfer cache) |
| `Tab::sync_excluder` copy-parameters dialog (`Tab.cpp:9410-9564`) | Constructor 3: title `Modify parameters of <targets>`; action line is the caller's header question; buttons Yes, No (no Remember, no wiki, no Cancel button); table columns are `Settings` plus one column per extruder/variant with the source column highlighted; target cells have a checkbox only when their value differs from the source; all-check boxes; Yes copies ticked target slices; No cancels; if nothing differs a message `No modifications need to be copied.` is shown (`Tab.cpp:9525-9564`, `UnsavedChangesDialog.cpp:884-931,1477-1754`) | Applies the copied per-index slices to `m_config`, reloads and updates the tab (`Tab.cpp:9544-9562`) | No `sync_excluder` / `SyncExtruderParams` implementation in `web/app/src` or `crates` | **missing (F)** |
| `ParamsDialog` close (`ParamsDialog.cpp:63-77`) | Call to `may_discard_current_dirty_preset()` is inside `#if 0`; the live close path just hides after temperature validation | — | Ares dialogs are immediate; no close-time preset prompt | **same (dead native branch)** |

### 1.3 Printer / nozzle change call chains

- **Printer preset combo / physical printer / delete replacement**: `Plater::priv::on_select_preset`
  and `PresetComboBox::selection_is_changed_according_to_physical_printers` call
  `Tab::select_preset` (`Plater.cpp:13071,13044-13071`; `PresetComboBoxes.cpp:871,1082-1105`).
- **Nozzle / Variant change**: `Sidebar::priv::switch_diameter_to` calls
  `get_tab(Preset::TYPE_PRINTER)->select_preset(preset->name)` (`Plater.cpp:1912-1956`); the
  same printer-tab `select_preset` path runs, so a dirty printer preset enters the first
  window with no Transfer, and dirty compatible process/filament presets enter the printer
  dependent dialog with `no_transfer_variant` when `printer_extruder_variant` differs.
- **`may_switch_to_SLA_preset`**: only checks `model_has_multi_part_objects` and returns
  false; it does **not** open a dialog in this 2.5.5 tree (`GUI_App.cpp:10022-10029`).
  It is called by `Tab::select_preset` before an FFF->SLA switch and by ConfigWizard
  (`Tab.cpp:7640`, `ConfigWizard.cpp:2417`).
- **Ares nozzle/printer entry**: `selectPrinterVariant`/`selectPrinterModel`/`selectPrinter`
  all go through `requestPrinterSelection` -> `confirmPrinterLeave` (`presets.ts:214-245,355-384`;
  `presetSwitch.ts:222-285`), which currently has the missing dirty-printer branch above.

### 1.4 SyncExtruderParams (H2D originals)

Trigger: only the user's click on the extruder-sync button (`m_extruder_sync` `EVT_BUTTON` -> `sync_excluder()`, `Tab.cpp:568-573`); programmatic printer/project switches do not call it. Window-relative button coordinate in the 1360x900 root with the window at (80,50): (410,546); dialog Yes (610,633), No (730,633).

H2D `0.20mm Standard @BBL H2D`, Advanced settings, Speed page, Left SF Outer wall 200 -> 150:
![Original SyncExtruderParams dialog](2026-12-31-sync-extruder-dialog.png)
Settings | Left SF (source, red) | Right SF checkbox value; header "Do you want to modify the following parameters of the right nozzle to that of the left nozzle?"; Yes/No.

![Original no modifications message](2026-12-31-sync-extruder-no-modifications.png)
After Yes, clicking sync on Right SF with equal values shows "No modifications need to be copied.".

![Original after Yes](2026-12-31-sync-extruder-after-yes.png)
Right SF Outer wall 150 after Yes.

![Original after No](2026-12-31-sync-extruder-after-no.png)
After editing Left SF to 160 and clicking No, Right SF stays 150.

---

## 2. The list inside the first window

Native `update_tree` (`UnsavedChangesDialog.cpp:1826-1955`) builds the rows; `update_list`
(`:1477-1754`) lays them out; `DiffViewCtrl::Append` and `get_short_string` (`:717-753`)
clip values; `ConfigValueFormatter.cpp:73-319` formats values.

| Aspect | Native 2.5.5 | Ares today (file:line) | Status |
|---|---|---|---|
| Root nodes | The first window has **no** preset root node; it emits type headers only for Process (`Process settings`), Material (`Material settings`), Printer (`Printer settings`); SLA print/material types get no type header (`emit_type_header`, `:1568-1584`) | `UnsavedChangesDialog.tsx:50-104,359-470` emits a type row for every section with `PRESET_TYPE_TITLE` (`presetChangeLayout.ts:107-111`); only process/filament/machine exist | **different** (no SLA; type row checkbox rule) |
| Type order | `PRESET_TYPE_ORDER = {PRINTER, FILAMENT, SLA_MATERIAL, PRINT, SLA_PRINT}` (`:617-624`); rows sorted by type rank, then tab order (`build_tab_order_map`, `:626-646`), then extruder/variant anchors (`:1487-1509`) | `PRESET_TYPE_ORDER = ["process", "filament", "machine"]` (`presetChangeLayout.ts:113`), rows sorted by placement order then key (`UnsavedChangesDialog.tsx:74-77`) | **same** (machine, filament, process) |
| Categories, groups, option labels | From `Search::SettingsIndex` (`index.get_option`), option order from the settings pages; options not in the index are skipped (`variant_index == -2`, `:1884-1891`); synthetic `extruders_count` row only for FFF printer when `nozzle_diameter` sizes differ, label `Extruder count`, category `General`, group `Capabilities` (`:1844-1857`) | Static layout maps `presetLayout`/`processLayout` (`presetChangeLayout.ts:65-105`); fallback to `def.category`/`Others` and shows keys absent from the index; `extruders_count` synthetic row from `rows_of` when `nozzle_diameter` is a list and counts differ (`preset_transfer.rs:128-200`); page/group/row labels from the same layout | **same** (layout rows; hidden mode rule matches 2.5.5) |
| Variant / extruder labels | Ambiguous option names get `<variant>: <category>`; named extruder on a multi-extruder printer uses translated `Extruder N` and on the extruder page replaces the category; `several_dirty_on_extruder` appends `(variant)` (`:1895-1934`) | `presetRowPlacement` implements the same variant/ambiguous/named-extruder logic with BBL `Left/Right Extruder` special case (`presetChangeLayout.ts:65-105`) | **same** |
| Columns | `Settings` / `Old Value` / `New Value`; column width 190 DIP first / 150 DIP values; label ellipsized; value width 140 DIP (`:990-1020,1538-1565`) | Table with `Settings` / `Old Value` / `New Value`; values maxWidth 220 px, ellipsis (`UnsavedChangesDialog.tsx:340-460`) | **different** (geometry) |
| Check marks | Every type/category/group/option has a checkbox (option checkbox hidden for `extruders_count`); all-box hidden when only one child; clicking a parent toggles all children; parent half-checked when some children ticked; unchecked rows are disabled/grey (`:1110-1186,1477-1754,1816-1824`; `DiffModel::UpdateItemEnabling`, `:381-396`) | Ares renders the same hierarchy with tri-state `SelectBox` for type/page/group/all and per-row boxes, hides `extruders_count` box, and tracks checked sets (`UnsavedChangesDialog.tsx:110-142,204-245,359-460`); no grey/disabled visual state on unchecked rows (no CSS for `.unsaved-*`) | **same** (tri-state, grey unticked, hidden extruders_count box) |
| Old/new value text | `ConfigValueFormatter.cpp:73-319`: missing option -> `N/A`; scalar/indexed nil -> `N/A`; out-of-range/undefined -> `Undefined` (or empty for some); ints comma-joined when unindexed; bool `true`/`false`; percent integer `%`; percents/floats with `double_to_string`; `float_or_percent` value + `%`; unindexed `floats_or_percents` serializes whole vector (nil entries appear as `nil`), indexed nil -> `N/A`; strings special `compatible_printers`/`compatible_prints` -> `All` or newline list, `gui_flags == "serialized"` -> semicolon-joined; enums labels (infill pattern subset map; invalid -> `Undefined`/empty); points `[x,y]`; `printable_area`/`thumbnails`/`head_wrap_detect_zone`/`wrapping_exclude_area` polygon text, `bed_exclude_area` serialized; indexed `#n` selects that element | `presetValueText.ts:91-249` ports the same formatter over raw values and `ConfigOptionDef`: `N/A`, `Undefined`, `nil` in unindexed floats-or-percents, enums, percentages, vectors, points, serialized strings; `presetValueText.ts:1-88` helpers | **same** (text values and colours) |
| Colours | Any value starting `#` is rendered as a solid colour swatch in old/new columns, with the other side showing `Undefined` when it is empty/not a colour (`ModelNode` constructor, `:184-229`); `#` value is not shown as text | No colour branch in `presetValueText.ts`/`UnsavedChangesDialog.tsx`; a hex string is shown as text; missing side is `N/A` | **same** (swatch, `Undefined` opposite side) |
| G-code / long values | `get_short_string` truncates at 30 chars or first newline before 30 and appends `...`; `has_icon`/compare button is decided by `value_clips` (newline or pixel width > 140 DIP); table cell replaces newlines with spaces and trims left; tooltip keeps original text, capped at 500 chars with `...\n\nClick the compare button to see the full value.`; compare button is an icon with tooltip `Compare the full values` (`:738-753,1468-1475,1538-1565,1638-1657`) | `clipsValue` = newline or `text.length > 60`; `tooltipText` cap 500 with same suffix; cell renders text with `whiteSpace: nowrap`; compare button is visible text `Compare the full values` (`UnsavedChangesDialog.tsx:46-48,411-460`); no context menu/item activation path | **same** (30 char/newline short, 140 px/newline clip, icon tooltip) |
| Old/new colours and disabled styling | Old value default text colour, new value modified colour (orange/modified label colour); unchecked rows switch text/icons to grey (`ModelNode::UpdateEnabling`, `:231-260`; `make_value_col`, `:1541-1565`) | No CSS for `.unsaved-value`/rows and no class based on selection; plain text | **same** (old/new colours, grey unticked rows) |
| Full-compare window | `FullCompareDialog` (`:1993-2088`): opened by the row compare button, by context menu or item activation on a long row (`context_menu`, `:755-791`); title = option name; headers = the column titles (`Old Value`/`New Value` or `Left Preset Value`/`Right Preset Value`); splits values into line sets (replaces spaces with newlines when there is no newline), highlights only differing lines in bold modified colour; read-only rich text; `OK` button; resizable | `CompareDialog` (`UnsavedChangesDialog.tsx:144-181`): only from the compare button; raw `<pre>` old/new text, no line splitting/bold diff; fixed `Old Value`/`New Value` headings; `Close` button instead of `OK`; no context menu/activation | **same** (shared FullCompare, Left/Right headers, line diff, OK, double-click/context menu) |

### 2.1 Tooltips and wiki

| Item | Native 2.5.5 | Ares today (file:line) | Status |
|---|---|---|---|
| Value tooltip | Only when `may_clip && value_clips`; full value up to 500 chars + `...\n\nClick the compare button to see the full value.`; otherwise native label tooltip only when text wider than its cell (`make_value_col`, `:1541-1565`) | `title` set only when `row.clipped`, same 500-char cap/suffix (`UnsavedChangesDialog.tsx:46-48,435-458`) | **same** (140 px/newline clip threshold, 500 char cap) |
| Button tooltips | Constructor 2 only: Transfer `All "New Value" settings modified in\n"<old>"\nwill be transferred to\n"<new>".`; Discard `Switch to\n"<new>"\ndiscarding any changes made in\n"<old>".`; Save `All "New Value" settings are saved in\n"<old>"\nand "<new>" will open without any changes.`; empty target becomes `the new profile` (`:1196-1220`). Constructor 1 has none | Always set when `sections.length > 0`, using only the first section's source/destination (`UnsavedChangesDialog.tsx:310-320,481-502`), including project dialogs | **different** (tooltips also on project dialogs) |
| Wiki button | Constructor 2 only; tooltip `Wiki Guide\nhttps://www.orcaslicer.com/wiki/transfer_discard_changes`; opens browser (`:1123-1131`) | None | **same** (22px wiki button, Wiki Guide tooltip, aria-label) |

### 2.2 Remember my choice and its preference row

| Item | Native 2.5.5 | Ares today (file:line) | Status |
|---|---|---|---|
| Storage | AppConfig key `save_preset_choise`; value is the string of `int(Action)`: 1 Transfer, 2 Discard, 3 Save (`ShowModal`, `:915-930`; `Action` enum in `.hpp:246-252`) | `storedConfig.savePresetChoice` number 1/2/3, saved to localStorage `ares.config` (`unsavedChanges.ts:87,114-117`; `persistence.ts:94,203,255-257`) | **same mapping/storage** (different file) |
| When shown / saved | Checkbox visible only with `REMEMBER_CHOISE`; stored only when modal returns non-cancel and checkbox checked; Cancel via close box stores nothing (`:923-928`) | `req.remember` controls checkbox (`UnsavedChangesDialog.tsx:472-479`); `finish()` stores when `remember && action !== "cancel"` (`:227-233`) | **same** |
| Replay condition | `(m_buttons & REMEMBER_CHOISE) && choise nonempty && (1 << result) & (m_buttons | DONT_SAVE)`: returns 0 immediately with `m_exit_action=Action(result)`. Bit test: Transfer (1) needs `KEEP` (2), Discard (2) needs `SAVE` (4), Save (3) always passes because `DONT_SAVE` (8) is OR'ed. Remembered Save therefore closes the dialog without `save()` having filled `names_and_types` (native quirk) | `rememberedPresetAction` (`preset_transfer.rs:488-504`) now returns Save too (always allowed, matching the native bit test). `askUnsavedPresetDialog` (`unsavedChanges.ts:90-135`) handles a remembered Save by saving all ticked rows through `onSave` when no name dialog is needed (own presets), and by opening the dialog when a system/default/bundle preset needs a name; it does not reproduce the native empty-`names_and_types` loss quirk | **different (intentional)**: remembered Save saves all rows instead of losing them; Transfer/Discard gating matches native bits |
| Compatibility check of the edited dependent preset | `Tab.cpp:7613-7619,7661-7665` tests `get_edited_preset_with_vendor_profile()` (the edited preset), so editing its `compatible_printers`/`compatible_prints` list or condition can change whether the question is asked | `presetSwitch.ts:169-204,240-285` checks the stored name through `catalog.filterCompatible(...)`. The page renders `compatible_printers`/`compatible_prints` as read-only `widget` rows (`SettingsPages.tsx:192`) but `compatible_printers_condition`/`compatible_prints_condition` as editable option rows (`presetLayout.ts:702-727`); an edit of a condition on a preset with an empty compatible list can therefore still change native compatibility while Ares checks the stored name (left as a limitation in this slice) | **different (condition edits only)** |
| Preference row | Preferences > Control > `Clear my choice on...` > `Unsaved presets` [Clear], tooltip `Clear my choice on the unsaved presets.` clears `save_preset_choise`; sibling `Unsaved projects` clears `save_project_choise` (`Preferences.cpp:1975-1986`) | `ClearChoices.tsx:1-30` under Control; calls `clearSavePresetChoice` / `clearSaveProjectChoice` (`persistence.ts:255-261`) | **same** (labels/behaviour) |

---

## 3. What Transfer, Save and Discard write (first window)

| Case | Native 2.5.5 | Ares today (file:line) | Status |
|---|---|---|---|
| Preset-switch Transfer (constructor 2, `Tab::may_discard_current_dirty_preset`) | Selected options keep `#index` (from `UnsavedChangesDialog::options_by_selection`, `:1940-1954`); `cache_config_diff(selected_options)` stores keys + values from the edited config; after selecting the new preset, `apply_config_from_cache` calls `apply_only` with `#index` (copies only those vector slots; target vectors resize/pad from first value when index is beyond length); printer `extruders_count` is removed and `cache_extruder_cnt` makes `apply_extruder_cnt_from_cache` call `set_num_extruders(source count)` first (`Tab.cpp:7864-7938,2795-2823,8796-8815`; `Config.cpp:484-535`; `Config.hpp:451-475`) | `preset_transfer.rs:263-353`: selected rows with `#index` call `set_value` on target config, replacing that index (or resizing/padding if absent); printer rows cannot transfer; `transferSelected` computes overrides relative to destination (`unsavedChanges.ts:181-204`); `presetSwitch.ts:99-110` sets target draft to those overrides | **same for indexed slots**; **different** variant drop rule (native checks target `m_options_list`; Ares checks `whole_list` registry, `preset_transfer.rs:322-331`) |
| New/Open-project Transfer (constructor 1, `check_and_keep`) | Selected option keys have `#index` stripped (`selected_options2`); `cache_config_diff` stores **whole** values under pure keys; printer removes `extruders_count` and caches extruder count; after reset `apply_keeped_preset_modifications` applies the cache; if all rows are ticked and not called from ConfigWizard, no cache is made and the dirty preset stays as-is (`GUI_App.cpp:9440-9483`; `Plater.cpp:10941-10944`) | `keepSections` (`unsavedProject.ts:38-57`) calls `preset_keep_config` (`preset_transfer.rs:515-545`): all ticked -> edited config; otherwise start from original, resize printer extruders when `extruders_count` ticked, copy whole values for ticked pure keys; then writes drafts | **same effective write** (printer resize uses `resize_printer_extruders`, `preset_transfer.rs:547-...`) |
| Save (constructor 2) | Unticked rows reverted in edited preset (`apply_only(selected_preset.config, unselected_options)`), then saved under `name`; `!can_overwrite` (default/system/from_bundle) opens SavePresetDialog; saving a different type uses `save_changes_for_preset`; `save_to_project` comes from dialog; multi-extruder filament colour update after saving filament (`Tab.cpp:7868-7898`; `UnsavedChangesDialog.cpp:1316-1400`; `Preset.hpp:284`) | `askPresetLeave` save (`presetSwitch.ts:81-95`): `presetSavedConfig` reverts unticked rows (`preset_transfer.rs:379-...`), `persistEditedPreset` (`presetSwitch.ts:25-53`); `UnsavedChangesDialog.tsx:262-309` opens SaveProcessDialog/SaveFilamentDialog for a single non-machine system/default/bundle, or `PresetSaveNamesDialog` for multiple/needs; own presets overwrite without dialog | **different UI**: Ares uses its own Save dialogs rather than `SavePresetDialog`; own-preset overwrite and unselected-revert match |
| Save (constructor 1) | `save()` with `dependent_presets == nullptr`: collects every dirty preset of the current technology; `types_for_save` only for `!can_overwrite`; opens one SavePresetDialog for those types; on OK updates names and `save_to_project` for all entries; Cancel sets `m_exit_action=Discard` and returns false leaving the first dialog open (`UnsavedChangesDialog.cpp:1345-1390`). `check_and_save`: `save_changes_for_preset(name,type,unselected,save_to_project)` then `load_current_presets(false)` and `export_selections`; `check_and_keep`: same then reset modifications (`GUI_App.cpp:9369-9387,9436-9451`) | `unsavedProject.ts:59-98,112-136`: `saveSections` sorts process/filament/machine, saves selected rows via `presetSavedConfig`, opens `PresetSaveNamesDialog` only for sections whose info is system/default/from_bundle; single non-machine system preset goes to SaveProcessDialog/SaveFilamentDialog; after save `clearPresetDrafts` / finish | **different UI/order**; name-dialog trigger matches `!can_overwrite` |
| Discard | `check_and_keep`: `reset_modifications` discards dirty presets of current technology and reloads (`GUI_App.cpp:9423-9435`); `check_and_save`: caller resets/loads/exits; `Tab::may_discard`: `discard_current_changes` for current/dependent as appropriate (`Tab.cpp:7604-7680,7870`) | `unsavedProject.ts:9-16` clears all drafts; `presetSwitch.ts` drops the source draft on discard; save/discard clears edits | **same effective** |
| `no_transfer_variant` warning and drops | `Tab::may_discard` transfer: for each selected option with `#`, if base is absent from the target tab's `m_options_list`, clears it and sets `has_variants`; if any, shows `MessageDialog` title `Use Modified Value`, text `Switching to a printer with different extruder types or numbers will discard or reset changes to extruder or multi-nozzle-related parameters.`; removes cleared keys; then caches the rest (`Tab.cpp:7899-7918`) | `preset_transfer.rs:307-331` sets `no_transfer_variant` for `FollowsPrinter` process/filament when old/new `printer_extruder_variant` differ; drops every selected `#` row whose base is not `PresetConfig::whole_list`; `unsavedChanges.ts:199-201` shows notice title/text; notice only when `dropped_variant_options` non-empty | **different drop predicate**; notice text/title same |
| Transfer to other printer's nozzle count | Pure-key whole-vector copy (check_and_keep/compare) or indexed copy (preset switch); check_and_keep printer `extruders_count` resizes via `set_num_extruders`; compare-preset printer transfer removes `extruders_count`, calls `cache_extruder_cnt(&preset_from->config)`, then copies whole selected option values, so target gets the source vector length/count (`Tab.cpp:8235-8261,2795-2823`) | First-window check_and_keep: `preset_keep_config` resizes printer when `extruders_count` ticked (`preset_transfer.rs:530-545`); first-window preset switch: indexed `set_value` (`preset_transfer.rs:240-261`); Compare presets transfer missing | **same** (compare transfer resize; first-window paths) |

---

## 4. Compare presets (`DiffPresetDialog`)

`DiffPresetDialog` is a `LazyInstance` created by `MainFrame::make_diff_dialog`
(`MainFrame.cpp:415,989-1017`) and bound to `EVT_DIFF_DIALOG_TRANSFER`; the dialog itself is
in `UnsavedChangesDialog.cpp:2091-2649`. Ares has **no Compare presets UI or state**:
`web/app/src/sidebar/SettingsDialog.tsx:186-274` has Save As and Delete but no Compare
button; `Sidebar.tsx` has no compare action; no `DiffPresetDialog`/`DiffModel` equivalent
exists in `web/app/src` or `crates/ares-core/src`.

| Aspect | Native 2.5.5 | Ares today | Status |
|---|---|---|---|
| Filament side start | When slot 2 is selected in the sidebar, the original's Compare presets filament side starts at that slot's preset: `PlaterPresetComboBox::switch_to_tab` selects the slot preset in `PresetBundle::filaments` (`PresetComboBoxes.cpp:1075-1086`), and `update_bundles_from_app` copies it into both sides (`UnsavedChangesDialog.cpp:2344-2351`) | Ares starts with the selected sidebar slot's preset (`selection.filaments[filamentSlot]`) and transfers into that slot | **same** |
| Opening | ParamsPanel compare button (`m_compare_btn`, icon `compare`, tooltip `Compare presets`) calls `DiffPresetDialog::ensure()->show()` for all types (`ParamsPanel.cpp:312-314,447`); `Tab::compare_preset()` calls `show(m_type)` but the tab button is commented out in this source (`Tab.cpp:332-344,665,8230-8233`) | No button, no dialog, no state (`SettingsDialog.tsx:186-274`; grep for Compare presets absent) | **same** |
| Bundles and preset boxes | Copies the whole app `PresetBundle` into left and right copies (`update_bundles_from_app`, `:2344-2350`); creates one pair of `PresetComboBox` + `equal` button per type in `PRESET_TYPE_ORDER`; initial selection is each collection's selected preset; printer row always shown; FFF shows printer + process + filament, SLA shows printer + sla_print + sla_material; a specific `show(type)` shows only that type (`:2091-2135,2323-2342,2352-2369`) | — | **same** (system printers, imported, Show all) |
| Equal button | Copies left selection to right, updates compatibility when in all-types view, updates tree; icon `equal` when same, `not_equal` when differing, `question` with tooltip for missing preset/different technology (`:2123-2134,2426-2451,2566-2622`) | — | **same** |
| Show all presets | Checkbox `Show all presets (including incompatible)`; toggles `show_all` on left/right combos for every non-printer type; in all-types view re-runs `update_tree` (`:2137-2151`) | — | **same** |
| Compatibility | Choosing a printer/process updates the affected bundle's compatible presets and dependent combo lists; in all-types view the printer technology can switch and visibility is rebuilt (`:2566-2622`) | — | **same** (OnlyIfWasCompatible, compatibility updates) |
| Tree structure | `DiffViewCtrl` columns: hidden toggle `✔`, icon+text, `Left Preset Value`, `Right Preset Value`; tree hidden when no differences; `DiffModel::AddPreset` creates a root `"left" vs "right"` with type icon; categories/groups/options appended in tab order (`:2164-2177,2404-2526`; `DiffModel`, `:274-345`) | — | **same** (root, groups, node dots, columns) |
| Diff computation | `dirty_options` with `deep_compare` true for printer/filament/SLA material, false for print/SLA print; printer special case compares right->left when left FFF `extruder_colour` length < right; equal -> equal icon and no rows; missing preset -> `One of the presets does not exist`; different printer technology -> `Compared presets has different printer technology`; printer `extruders_count` synthetic row when FFF `extruder_colour` lengths differ; options absent from the settings index skipped (`:2420-2510`) | — | **same** (core compare, mode rule, deep/shallow, messages) |
| Check marks / selection | Toggle column hidden until `Transfer values from left to right` is checked; row toggles default true; toggling a node updates children and parents (parent on if any child on; unchecked nodes grey); `m_empty_selection` tracks whether any option is ticked (`:793-814,2241-2267`; `DiffModel::UpdateItemEnabling`, `:381-396`) | — | **same** (toggle column, propagation, grey unticked) |
| Transfer checkbox and button conditions | `Transfer values from left to right` checkbox (tooltip `If enabled, this dialog can be used for transfer selected values from left to right preset.`) shows the toggle column and the Transfer/Cancel buttons when a tree exists and `left_name != right_name`; Transfer is enabled only if at least one option is ticked and every visible type passes `enable_transfer`: if the app's edited preset for that type is dirty, the right preset must be that edited preset; otherwise any right preset; disabled while shown displays `You can only transfer to current active profile because it has been modified.`; Transfer tooltip says selected options are transferred and newly modified presets will be selected in settings tabs; Cancel hides; Transfer hides and posts the transfer event (`:2180-2239,2241-2267,2495-2525`) | — | **same** (tooltip, dirty active rule, Cancel) |
| What Transfer writes | MainFrame handler calls `Tab::transfer_options(left_name, right_name, selected_options(type))` for the view type or all types; `DiffViewCtrl::options` returns **pure keys** (`get_pure_opt_key`), so selected rows copy whole option values from the left preset config (`cache_config_diff(options, &preset_from->config)`); printer removes `extruders_count` and caches source extruder count; if right != edited preset name, `select_preset(right)` runs (may trigger the first window if current dirty); then `apply_config_from_cache()` and `load_current_preset()`; no save (`MainFrame.cpp:989-1017`; `Tab.cpp:816-826,8235-8261`) | — | **same** (whole values, extruders_count resize) |
| Save As / open-dialog refresh | The dialog has no Save/Save As button of its own (only Transfer and Cancel); after a preset is saved in the settings tab, `Tab::save_preset` calls `diff_dialog->update_presets(m_type)` when the dialog is open, refreshing that type's combos/tree (`Tab.cpp:8399-8401`; `:2371-2394`) | — | **different** (no open-dialog refresh) |
| Long-value compare in compare tree | `DiffViewCtrl::Append` shortens values with the 30-char/newline rule; context menu or item activation on a long row opens `FullCompareDialog` with the `Left Preset Value`/`Right Preset Value` headers and bold line differences (`:717-791`) | — | **same** (short rule, FullCompare, headers, line diff) |

---

## 5. Multi-extruder / nozzle-variant copy dialog (`SyncExtruderParams`)

| Aspect | Native 2.5.5 | Ares today | Status |
|---|---|---|---|
| Opened from | `Tab::sync_excluder` when the active page/extruder switch has copy targets and at least one dirty option differs (`Tab.cpp:9410-9564`) | No copy-parameters action/dialog in `web/app/src` | **missing (F)** |
| Title, header, buttons | Constructor 3: title `Modify parameters of <targets>`; action line is the caller's question (`Do you want to copy the following parameters of ... to ...?` or Bambu toolhead wording); buttons `Yes` (first, confirm) and `No` (second); no Remember, no wiki, no Cancel button; close box cancels (`:884-931,1169-1186`; `Tab.cpp:9538-9542`) | — | **missing** |
| Table | `Settings` column plus one value column per source/target column (extruder or nozzle variant); source header highlighted; source values modified colour; target cells have a checkbox only when any stride value differs from source; target without value is blank; all-check boxes at header/category/group/row; `Motion ability` stride 2; per-column widths fitted (`:1030-1100,1477-1754`; `Tab.cpp:9417-9542`) | — | **missing** |
| Result | `Yes` copies each ticked `(option,index)` slice into `m_config`, reloads config, updates changed UI; `No` closes; if no differing options, message `No modifications need to be copied.` (`Tab.cpp:9525-9564`) | — | **missing** |

---

### E3 Transfer case list

1. A tree without differences hides the Transfer checkbox and buttons; a tree with differences shows
   `Transfer values from left to right` with the tooltip `If enabled, this dialog can be used for
   transfer selected values from left to right preset.`.
2. Before the checkbox is ticked there is no Transfer/Cancel button and no row checkbox column;
   ticking it shows both buttons and a checked row checkbox per option, and unchecking rows greys
   them and excludes their pure keys.
3. Transfer is enabled only with at least one ticked option and when, for every visible type whose
   app edited preset is dirty, the right preset is that edited preset; otherwise it is disabled and
   the bottom line shows `You can only transfer to current active profile because it has been
   modified.` (only when an option is ticked).
4. The checkbox and the Transfer button expose their hover texts; hovering Transfer shows the
   transfer text in the bottom line and leaving restores it.
5. Transfer writes only ticked options from the left preset config (including left unsaved edits)
   as whole option values into the right preset's draft; unticked options stay on the right preset,
   a right preset different from the active one becomes selected, and the dialog closes.
6. A selected printer `extruders_count` row resizes the right printer preset to the left nozzle
   count (all extruder vectors resized) before copying the other ticked values.
7. Cancel closes the dialog without selecting the right preset or changing drafts.
8. Rows stay visible/hidden with the tree: equal left/right hides the edit controls, a new
   difference brings them back with the checkbox state kept.

### Implementation status after slices A–D

- A (printer dirty prompt) and B (compatible dependent presets / variant drop warning) are in
  `43d22ff661`, `68e1b0c758`, `698c2d839f`, `a5b6397bbc`.
- C (no extra Cancel button; remembered Save) is in `701a360040`, `61cb36638f`; preference row
  was already present.
- D (type order, `: unsaved changes` titles, colour swatches, new/unticked colours, clip
  rule, dependent-only tooltips + wiki link, FullCompare marked lines and OK) is in
  `d00e5eee4c`, `97e5137bab`.
- Corrections after A–D: full compare keeps the stored text and only marks differing
  tokens, the remembered Save is answered only by `rememberedPresetAction`, the wiki button
  is the round `toolbar_wiki` icon, and `textWidth` has no missing-context branches
  (`3376ab2d56`, `68f53a9f92`, `138a3a7700`, `c02329e17f`).
- E1 core: `preset_compare` compares one type (deep for printer/filament, shallow for
  process), skips hidden options, synthesises `extruders_count` when FFF `extruder_colour`
  lengths differ, returns the missing/technology messages, and sorts rows by tab order from
  the generated layout tables; `preset_names` lists the visible presets of a type
  (`955565389a`, `d107b64ef3`, `37a3450cf0`). Core tests `preset_compare` 4/4 pass.
- E2 page (read-only): the Process header has the `Compare presets` button; the lazy dialog
  shows the three preset pairs with equal/not_equal/question buttons, `Show all presets
  (including incompatible)` toggling compatible lists, and the two-column tree grouped by
  category/group with messages when no rows are shown. No Transfer yet
  (`5b6b539647`, `7d5117d47e`). `comparePresets.spec.ts` and `unsavedPresetSwitch.spec.ts`
  11/11 pass; typecheck and fmt:check pass.

![Original 2.5.5 compare presets (left) and Ares read-only dialog (right)](2026-12-31-compare-presets-read-only.png)

*Original 2.5.5 process comparison and the Ares read-only Compare presets window.*

![Same two presets in 2.5.5 and Ares: 0.20mm Standard @BBL X1C vs 0.20mm Strength @BBL X1C](2026-12-31-compare-transfer-same-presets.png)

*The same X1C process pair in the 2.5.5 window (left) and the Ares Compare presets window (right).*

- First-window layout correction (A): the list is now a full-width fixed 50/25/25 % table
  with a grey heading row, left-aligned type/page/group/option indentation (8/22/36/50 px),
  a fixed 240 px scrolling list and a 22 x 22 non-shrinking wiki button; the 320 px viewport
  keeps everything inside the window (`5a33385352`, `7be6288ab4`, `670136aff2`). Pictures:
  `2026-12-31-unsaved-window-light.png` and `-dark.png`.
- Compare presets (B): the printer box lists the installed visible printers through
  `catalog.printers`, the comparison order includes layout widget rows (`printable_area` and
  others), and the browser test checks the printer, process and filament pairs against the
  2.5.5 pictures (including indexed values at N for `#N` keys)
  (`5e7c28ad3c`, `82b11afb49`). The outdated Stinger transfer test now switches to the
  incompatible Creality Ender-3 (`3e3a9bc856`).

- E2b review repairs: printer boxes use `systemPrinters` + imported user printers; the filament
  list with Show all off keeps visible installed/user presets; `preset_compare` applies the
  selected preset's unsaved edits on either side and returns `different` from `dirty_options`
  (childless `"A" vs "B"` root); compatibility updates replace dependents OnlyIfWasCompatible
  after a choice or equal; group icons are `node_dot`, root icons `cog`/`spool`/`printer`,
  General uses the Basic information icon; values follow `get_short_string`, colour bars,
  Undefined colour sides and FullCompare on double click/context menu; bottom text clears on
  an equal type (`fa1b8577b1`, `07c27b9b97`, `9436021ba8`).
- E3 Transfer: the checkbox and tooltip, row checkboxes and grey unticked state, Transfer and
  Cancel buttons, the dirty-active-preset enable rule and message, both hover texts, pure-key
  whole-value writes with left unsaved edits, target selection, and printer extruder-count
  resizing are implemented (`9bccdd6802`, `bb11229cfe` and the CSS follow-up).
- E3a/E3b follow-up: Start G-code shortening/FullCompare lines wrap at 320 px
  (`f94e5fbd55`); Transfer checkbox parent/child ticks and unticked grey rows, draft-as-unsaved
  title/leave question, the real-window Strength -> Standard project reference
  (`tests/parity/compare-transfer/x1c-strength-to-standard.3mf`) and its browser G-code
  comparison are covered. Process table gap checked: `TabPrint::build` has its Dependencies
  page commented out (`Tab.cpp:3556-3568`), so `processLayout` has no widget rows and
  `PROCESS_ORDER` needs no `compatible_printers` entry.

![Original 2.5.5 Transfer on and Ares light Transfer on](2026-12-31-compare-transfer-on-light.png)

![Original 2.5.5 Transfer on and Ares dark Transfer on](2026-12-31-compare-transfer-on-dark.png)

*Transfer checkbox on in the original 2.5.5 window and in Ares light and dark themes (the
original picture was taken after earlier steps had unticked the box; the source starts ticked,
`UnsavedChangesDialog.hpp:79` `m_toggle {true}`, as Ares shows): Simple mode rows and values
match row by row (Strength: Walls/Wall loops 6 vs 2; Infill/Sparse 25% vs
15%, Skin 25% vs 15%, Skeleton 25% vs 15%); differences: none.*

![Original 2.5.5 Advanced and Ares Advanced](2026-12-31-compare-transfer-same-presets-advanced.png)

*Advanced mode rows match row by row: the same Strength rows plus Speed/Other layers speed
Outer wall 60 vs 200, Inner wall 300 vs 300, Sparse 270 vs 270, Internal solid 250 vs 250, Top
200 vs 200; differences: none.*

Mode filter: `SettingsIndex::append_options`/`get_option` (`SettingsIndex.cpp:70-114,204-226`)
keeps hidden options without variants in every mode and skips hidden vector options (process and
printer vector types except `printable_area`, filament `FILAMENT_OPTIONS_WITH_VARIANT`) until the
mode shows them (`compareLayout.ts`, `compareVariants.ts`).

- Mode/perf/refactor follow-up: compare rows follow the settings mode (`Simple` hides the
  Speed vector rows, `Advanced` shows them with the same first-value display as 2.5.5); the
  aria-busy state waits for comparison results and `fddf0b2803` is reverted; `CompareTree` uses
  one container row component and `someTicked`; core timing with BBL+Creality loaded is 4009.7 ms
  for the first process compare (cold 8.1 MB catalog parse and collection resolution), then
  1.4-2.0 ms warm (no reparse per call); the page change measured 3076 ms total with three
  compare roundtrips of 1236/1246/1257 ms waiting behind the same-change compatibility/filter
  worker work.

- SyncExtruderParams (F) remains as proposed below.

## 6. Proposal in slices (each with a red test first)

The first-window and Compare tests should use the existing fixtures/specs where possible
(`unsavedPresetSwitch.spec.ts`, `unsavedPrinterChange.spec.ts`,
`unsavedProjectPresetChanges.spec.ts`, `multiExtruderVariant.spec.ts`) and compare with the
2.5.5 window/probe for cases the current specs do not cover. Every slice is red before its
change and green after; no slice mixes a test and its fix in one commit.

1. **First-window rendering and FullCompare parity.**
   Scope: type order (printer/filament/process for the supported kinds), title
   `caption: unsaved changes` for constructor-1 dialogs, `value_clips`-based compare-button
   visibility (newline or pixel width > 140 DIP, not 60 chars), colour swatches and
   `Undefined` opposite side, disabled/unchecked grey styling and old/new modified colours,
   button tooltips only for preset-switch dialogs, wiki icon in preset-switch dialogs,
   FullCompare line/space split, bold differing lines, `OK`, context-menu/item activation.
   Red test: extend `unsavedPresetSwitch.spec.ts` with a hex colour value, a 45-character
   value that clips natively, an unchecked row style assertion and a long G-code value whose
   compare dialog must mark differing lines bold and expose `OK`; fail on current Ares.

2. **Remembered Save and button/close semantics.**
   Scope: native remembered-Save replay (including the `names_and_types` consequence) or
   explicitly document the native quirk; verify remembered Transfer/Discard gating with
   saved/unsaved project (`1<<result & (m_buttons|DONT_SAVE)`), and remove/align the extra
   Cancel button if matching native window chrome is required.
   Red test: new project with `Remember my choice.` + Save (and the saved/unsaved project
   variants) in `unsavedProjectPresetChanges.spec.ts`; assert the next dialog skips or opens
   according to the native rule and that Save actually writes the selected rows; fail on
   Ares's `remembered !== "save"` branch (`unsavedChanges.ts:97`).

3. **Dirty printer preset switch.**
   Scope: ask before switching away from a dirty printer preset (including Variant/nozzle
   change), with `Transfer or discard changes`, header `You have changed some settings of
   preset "<printer>".\nYou can save or discard the preset values you have modified.`,
   buttons Discard and Save (no Transfer), wiki icon, indexed/whole save semantics.
   Red test: `unsavedPrinterChange.spec.ts` — edit a printer option, change the printer or
   Variant, expect the prompt; Cancel keeps printer and draft, Discard switches, Save opens
   the save dialog/overwrites own preset; current Ares shows no prompt and drops `printerDraft`
   (`presetSwitch.ts:222-285`, `presets.ts:327`).

4. **Compatibility gating of dependent dialogs and variant-drop rule.**
   Scope: do not ask when a dirty process/filament is compatible with the new process or
   printer; keep its draft on switch; ask only when incompatible; for printer switch with
   differing `printer_extruder_variant`, drop `#index` rows whose base is absent from the
   target tab's options list and show the `Use Modified Value` notice; keep cancel/transfer
   results matching native.
   Red test: `unsavedPrinterChange.spec.ts` with a compatible dirty process and a compatible
   dirty filament (native shows no prompt and keeps values; Ares currently prompts), plus a
   variant-row fixture whose base is absent from the target options list; fail on current
   `confirmPrinterLeave`/`confirmProcessDependentLeave` and `preset_transfer.rs:322-331`.

5. **Close-application preset prompt and remembered project choice.**
   Scope: `MainFrame` close path: first `close_with_confirm` project question with
   `save_project_choise`, then the `Closing application` preset dialog (`Discard`, `Save`,
   `Remember my choice.`, no Transfer) and Cancel veto; after Save/Discard close.
   Red test: `projectFileCommands.spec.ts` or a new `unsavedCloseApplication.spec.ts` that
   closes the app/page while a preset is dirty and asserts the preset dialog and remembered
   choice; current Ares only has browser `beforeunload` (`Shell.tsx:96-104`) and no preset
   prompt.

6. **ConfigWizard / GuideFrame / logout callers.**
   Scope: wire the constructor-1 `check_and_keep` flow with the postponed apply behavior
   (`is_called_from_configwizard`) for configuration changes and logout; captions/titles,
   `KEEP|SAVE` buttons (Transfer/Discard/Save, no Remember), cache-selected-strips-`#index`
   and apply after wizard close, Save/Discard/Cancel effects.
   Red test: configuration-change/GuideFrame flow in a new spec asserting the dialog title,
   Transfer/Discard/Save and that Transfer keeps selected whole values after the wizard
   closes; if logout UI is absent, a separate logout slice/test with the same assertion.
   Current Ares has no such callers.

7. **SyncExtruderParams copy-parameters dialog.**
   Scope: `sync_excluder` entry, constructor-3 table with per-extruder/variant columns,
   source highlight, per-target checkboxes only for differing stride values, Yes/No, all
   checks, `No modifications need to be copied.` message, applying ticked slices.
   Red test: `multiExtruderVariant.spec.ts` — edit a per-extruder/variant option on a
   multi-extruder fixture, open the copy action, expect the dialog and copy only the ticked
   target values; current Ares has no dialog.

8. **Compare presets read-only window.**
   Scope: sidebar `Compare presets` button, lazy singleton dialog, left/right preset boxes
   per type, visibility by printer technology and single-type mode, equal button, `Show all
   presets (including incompatible)`, compatibility updates, tree columns/root labels,
   deep/swap comparison, `extruders_count` row, missing/technology bottom messages, check
   marks and toggle column hidden until `Transfer values from left to right`, long-value
   compare through context menu/activation.
   Red test: new `comparePresets.spec.ts` opening Compare presets from the sidebar, choosing
   a different right process/filament, asserting the `"left" vs "right"` tree, old/right
   values, check-mark selection, Show all, equal reset, missing-preset message and compare
   dialog with Left/Right headers; fail because Ares has no dialog.

9. **Compare presets transfer and Save As refresh.**
   Scope: `Transfer values from left to right` checkbox, Transfer enable rules (any ticked
   row; dirty active preset only allows the current edited preset as right; disabled bottom
   message), Transfer/Cancel buttons, tooltip; `Tab::transfer_options` semantics: pure-key
   whole-value writes, printer `extruders_count` count change, `select_preset` when needed,
   `apply_config_from_cache`/`load_current_preset`, no save; `Tab::save_preset` refresh of an
   open compare dialog.
   Red test: `comparePresets.spec.ts` — dirty active process disables Transfer to a different
   right preset with the bottom message; after discarding edits, transfer a selected indexed
   and whole-vector option to the right preset and assert the target draft gets the whole
   left value (and printer target changes extruder count); use the 2.5.5 probe/window for the
   same steps; then save a preset and assert the open compare combos/tree refresh; fail on
   current missing dialog.

10. **SLA preset types in both windows.**
    Scope: add `SLA_PRINT`/`SLA_MATERIAL` rows (native type order includes them; no type
    header for SLA; deep compare only for SLA material; printer technology switch in compare
    visibility/compatibility). Ares currently has only `process|filament|machine` kinds.
    Red test: an SLA project fixture with dirty SLA print/material presets shows them in the
    first window and Compare presets with the native labels/buttons; fail until the preset
    kind support exists (coordinate with whoever adds SLA presets if that is a separate
    milestone).

### 1.5 SyncExtruderParams in Filament and Printer settings

`Tab::sync_excluder` (`Tab.cpp:9410-9564`) chooses columns by the active tab (`Tab.cpp:9430-9475`):

- Filament settings (`m_variant_combo` set): columns are every entry of `filament_extruder_variant` in order (`:9450-9453`); `position` gives a column only for `filament_options_with_variant` keys (`:9436-9438`), so common filament options are never offered. Titles are the variant tags; the header uses the copy sentence with variant names. A ticked cell copies that variant slice; `Yes` writes each selected `(option,index)` slice (`Tab.cpp:9552-9560`).
- Printer settings, page "Extruder" (`is_printer_extruder_page`): columns are all extruders (`:9454-9457`); options outside `printer_options_with_variant_1` use the extruder column itself (`:9438-9439`); per-variant options use `get_index_for_extruder` (`:9441-9446`).
- Printer settings, page "Motion ability": `stride = 2` (`:9418-9421`), columns are the source and `get_extruder_sync_targets` targets (`Tab.cpp:9259-9276`: same extruder type, same nozzle volume or Hybrid), each column position is `get_index_for_extruder(..., stride 2)` (`:9441-9446`); one row is an option with both Normal/Silent values, a ticked cell copies the pair together (`Tab.cpp:9552-9560`). Columns without a position are dropped; fewer than two columns means no window (`:9458-9475`).
- Checkboxes (`UnsavedChangesDialog.cpp:884-1260,1477-1720`): one box per differing target cell, `Select all` boxes on the corner, page, group and row only when covering more than one copy, column box only with more than two columns; source column is the modified colour. Yes copies the ticked target slices, No/Escape changes nothing.

Ares today: the process settings have the sync button/window (`SyncExtruder`); Filament settings (`SettingsDialog` filament tab, `filamentDrafts`) and Printer settings (`SettingsDialog` printer tab, `printerDraft`) show the changed values on their fields/pages but have no sync button or multi-column window yet. On an H2D project with two changed filament variants (e.g. `filament_flow_ratio` on Standard and High Flow) or two changed printer extruders (e.g. `retraction_length` on Extruder 1 and Extruder 2; `machine_max_acceleration_x` Normal and Silent together on Motion ability), Ares shows both values in the fields but offers no copy dialog.
