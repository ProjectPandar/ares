# Edit Custom G-code window (TODO 832)

Upstream: OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`),
`slic3r/GUI/EditGCodeDialog.cpp` / `.hpp`, `Tab.cpp`, `OptionsGroup.cpp`,
`IMEXModesCtrl.cpp`, `libslic3r/PrintConfig.cpp`,
`libslic3r/GCode/GCodeProcessor.cpp`.

The window is one modal dialog, `Edit Custom G-code (<key>)`, with OK and Cancel
(`EditGCodeDialog.cpp:58-59, 129`). It is the same window for every G-code field of the
printer, filament and process settings, and for the IMEX mode table's per-row G-code
box. This step only documents the original; no Ares code is changed.

## Pictures (original v2.5.5)

- `~/ares-evidence/w29/todo832/machine-start-opened.png` — `machine_start_gcode` just
  opened: search, collapsed groups, editor scrolled to the end with the caret at the end.
- `~/ares-evidence/w29/todo832/change-filament-specific.png` — the automatically expanded
  `Specific for change_filament_gcode` group with `next_extruder` selected; below the
  editor: bold `Next extruder`, `(integer)` and its tooltip. The tree column clips the
  group caption and long keys at its right edge (original layout).
- `~/ares-evidence/w29/todo832/search-hits.png` — search `layer`: only groups with
  matching keys remain, all enabled branches expanded, first match highlighted teal.
- `~/ares-evidence/w29/todo832/reserved-keyword.png` — `;TYPE:Custom` appended and OK
  pressed: warning modal with the singular message, title group `Machine start G-code`.

The probe project is `tests/parity/imex-plate-routing/idex-primary-two-colours-standard.3mf`
(Xplorer IDEX 0.4 nozzle), advanced mode, printer settings → Machine G-code.

## (a) Every place with the edit button

`OptionsGroup::build_field` adds the small edit icon only when the option has
`opt.is_code` **and** its `ConfigOptionsGroup` has an `edit_custom_gcode` callback
(`OptionsGroup.cpp:124-130`; tooltip `Edit Custom G-code`). `Tab::edit_custom_gcode`
opens `EditGCodeDialog(this, opt_key, get_custom_gcode(opt_key))` (`Tab.cpp:4446-4458`).
The callback is installed only on the groups below; other `is_code` rows have a
multi-line field but no edit icon.

| Scope / page | Group | Key | Callback / code |
|---|---|---|---|
| Process → Others | Change extrusion role G-code | `process_change_extrusion_role_gcode` | `Tab.cpp:3522-3531` |
| Filament → Advanced | Filament start G-code | `filament_start_gcode` | `Tab.cpp:5036-5045` |
| Filament → Advanced | Change extrusion role G-code | `filament_change_extrusion_role_gcode` | `Tab.cpp:5047-5056` |
| Filament → Advanced | Filament end G-code | `filament_end_gcode` | `Tab.cpp:5058-5067` |
| Printer → Machine G-code | File header G-code | `file_start_gcode` | `Tab.cpp:5705-5714` |
| Printer → Machine G-code | Machine start G-code | `machine_start_gcode` | `Tab.cpp:5716-5725` |
| Printer → Machine G-code | Machine end G-code | `machine_end_gcode` | `Tab.cpp:5727-5736` |
| Printer → Machine G-code | Printing by object G-code | `printing_by_object_gcode` | `Tab.cpp:5738-5747` |
| Printer → Machine G-code | Before layer change G-code | `before_layer_change_gcode` | `Tab.cpp:5750-5759` |
| Printer → Machine G-code | Layer change G-code | `layer_change_gcode` | `Tab.cpp:5761-5770` |
| Printer → Machine G-code | Timelapse G-code | `time_lapse_gcode` | `Tab.cpp:5772-5781` |
| Printer → Machine G-code | Clumping Detection G-code | `wrapping_detection_gcode` | `Tab.cpp:5783-5792` |
| Printer → Machine G-code | Change filament G-code | `change_filament_gcode` | `Tab.cpp:5794-5803` |
| Printer → Machine G-code | Change extrusion role G-code | `change_extrusion_role_gcode` | `Tab.cpp:5805-5814` |
| Printer → Machine G-code | Pause G-code | `machine_pause_gcode` | `Tab.cpp:5816-5824` |
| Printer → Machine G-code | Template Custom G-code | `template_custom_gcode` | `Tab.cpp:5826-5834` |
| Printer → Multimaterial → IDEX/IQEX Configuration → Modes row | per-row edit button (tooltip `Edit G-code / browse placeholders`) | `imex_mode_gcode` (not a printer option; the row's text) | `IMEXModesCtrl.cpp:735-745` |

All these pages/options are `advanced` (or hidden with the tab in simple mode). The IMEX
row passes key `imex_mode_gcode`; it is not in
`s_CustomGcodeSpecificPlaceholders`, so it gets no `Specific for ...` group, while the
placeholder name `imex_mode_gcode` itself exists in `OtherSlicingStatesConfigDef`
(`PrintConfig.cpp:13428`).

Rows that are `is_code = true` but have no `edit_custom_gcode` callback (no button):
`adaptive_pressure_advance_model` (`Tab.cpp:4842`), `small_area_infill_flow_compensation_model`
(`Tab.cpp:3154`), `filename_format` (`Tab.cpp:3517`), `post_process` (`Tab.cpp:3536`).

## (b) The tree and entry counts

Construction order in `EditGCodeDialog::init_params_list` (`EditGCodeDialog.cpp:181-271`):
`[Global] Slicing State` (Read Only, Read Write), `Slicing State`, `Print Statistics`,
`Objects Info`, `Dimensions`, `Temperatures`, `Timestamps`, then the optional
`Specific for <key>` group, expanded immediately (`:255-262`), then `Presets`.
Parameter text is the raw key; vector parameters append `[]`; `ParamType::FilamentVector`
would append `[current_extruder]` (`EditGCodeDialog.cpp:504-521`). `get_type` currently
returns only `Scalar` or `Vector` (`:176-179`), so no node is built as `FilamentVector`
today; the `[current_extruder]` insertion branch is latent.

Group icons: `custom-gcode_slicing-state_global`, `lock_closed`, `lock_open`,
`custom-gcode_slicing-state`, `custom-gcode_stats`, `custom-gcode_object-info`,
`custom-gcode_measure`, `custom-gcode_temperature`, `custom-gcode_time`,
`custom-gcode_gcode`, `cog`; parameter icons `custom-gcode_single` / `custom-gcode_vector`
(`EditGCodeDialog.cpp:189-250, 329, 459-465, 520`). `Presets` has subgroups `Print settings`
(`process`), `Filament settings` (`filament`), `Printer settings` (`printer`); each page
becomes a subgroup with the tab page's icon or `empty`, and preset options that are on
no page are appended directly under `Presets` (`:300-340`). Four `OtherPresetsConfigDef`
entries (`print_preset`, `filament_preset`, `printer_preset`, `physical_printer_preset`)
are appended under `Presets` after those subgroups (`:266-270`).

Counts from the v2.5.5 definition constructors (`PrintConfig.cpp:13350-13847`):

| Tree group | `machine_start_gcode` | `change_filament_gcode` | `filament_start_gcode` |
|---|---:|---:|---:|
| `[Global] Slicing State` — Read Only (1) + Read Write (4) | 5 | 5 | 5 |
| `Slicing State` (OtherSlicingStatesConfigDef) | 14 | 14 | 14 |
| `Print Statistics` | 20 | 20 | 20 |
| `Objects Info` | 6 | 6 | 6 |
| `Dimensions` | 9 | 9 | 9 |
| `Temperatures` | 8 | 8 | 8 |
| `Timestamps` | 7 | 7 | 7 |
| `Specific for <key>` | 0 (group omitted) | 63 (64 listed; `fan_speed` is `coNone` and skipped at `:258`) | 15 |
| `Presets` | same for all three keys | same | same |
| **Total without Presets** | **69** | **132** | **84** |

`Specific for machine_start_gcode` is omitted because its list is empty. The Presets
entries depend on the active printer/filament/print presets and their tab pages, not on
the G-code key; the tree still contains the three preset subgroups, their page subgroups
and the four preset-name entries above. The definition set has 155 entries / 154 unique
keys (`first_layer_temperature` is defined in both `TemperaturesConfigDef` and
`CustomGcodeSpecificConfigDef`; selection checks the specific definition first).

Selection details (`EditGCodeDialog.cpp:362-429`): lookup checks the specific definition,
then the read-only, read-write, other slicing, statistics, objects, dimensions,
temperatures, timestamps and other-presets definitions; if none is found **or** the
selected top-level category is `Presets`, the full preset config definition wins. Type
text is `none`, `float`, `integer`, `string`, `percent`, `float or percent`, `point`,
`bool`, `enum` or `undef`, with `[]` appended for vectors. Label is `key\n(type)` when
both labels are empty, `full_label > label\n(type)` when both exist, otherwise the one
label that exists. Tooltip is the definition's tooltip wrapped at 120 columns.

## (c) Insertion rules

Both a double-click (`wxEVT_DATAVIEW_ITEM_ACTIVATED`) and the `+` button call
`add_selected_value_to_gcode` (`EditGCodeDialog.cpp:343-360, 431-441`). The editor is a
multi-line `wxTextCtrl` initialised with the current value and insertion point at the end
(`:102-110`); the dialog returns its UTF-8 text on OK (`:161-165`).

| Selected node / cursor state | Text written | Selection / caret after |
|---|---|---|
| Scalar key `k`, caret not at the end | `k` | caret after `k` |
| Scalar key `k`, caret at the last position (including an empty editor, where `0 == GetLastPosition()`) | `\nk` | caret after `k` |
| Vector key `k` (node text `k[]`), caret not at end | `k[]` | caret between `[` and `]` (`new_pos - 1`) |
| Vector key `k`, caret at end | `\nk[]` | caret between `[` and `]` |
| `ParamType::FilamentVector` node `k[current_extruder]` | `k[current_extruder]` (with leading newline at end) | `current_extruder` selected (`new_pos - 17 .. new_pos - 1`); no current builder creates this node |

After insertion the editor gets focus (`:359`). `OK` runs
`validate_custom_gcode(custom_gcode_group_title(m_active_page, opt_key), edited_gcode)`,
then always writes the value with `set_custom_gcode`, marks dirty and updates
(`Tab.cpp:4446-4458`); a reserved-keyword warning does not cancel the write. In-place
field edits run the same validation through `validate_custom_gcode_cb`
(`Tab.cpp:4422-4432`). The title passed to the warning is the owning option group's
title (`Tab.cpp:4436-4444`), e.g. `Machine start G-code`, not the bare option label.

## (d) Search rules (`ParamsModel::RefreshSearch`)

`on_search_update` (`EditGCodeDialog.cpp:167-174`) lowercases the search box text and
calls `FinishSearch()` when empty, otherwise `RefreshSearch(search_text)` on every text
update; the search control has a search button and a cancel button (`:76-89`).

- On the first non-empty query, `StartSearch` records every node's current expansion
  state (`m_expanded_before_search`) and marks searching (`:539-546, 667-673`).
- Each node refreshes children first. A node with no enabled children is enabled only
  when it is a parameter node and its raw `text` contains the query; the first match
  position/length is stored for highlighting, otherwise it is disabled. A node with any
  enabled child is enabled (`:548-563`). Groups therefore survive if any descendant
  matches; groups and parameters are matched only on parameter key text (`key`, `key[]`,
  `key[current_extruder]`), not on group titles, labels or tooltips.
- The query is lowercased but node text is not (`:169, 555`); keys are lowercase, so
  matching is effectively case-insensitive for normal keys.
- After each refresh the model is cleared and reloaded, then every top-level group has
  all children expanded (`:675-681`). Disabled nodes disappear through
  `GetChildren` filtering (`:814-833`). Highlight wraps the first match in
  `<span bgcolor="#009688">` when markup is available (`:523-537`; Linux screenshot).
- Empty query calls `RefreshSearch("")` (which enables every parameter because the
  empty string is found at position 0), reloads, then `FinishSearch` enables all nodes,
  clears highlights and restores each node's saved expansion state; searching ends
  (`:565-574, 684-693`).

## (e) What Ares already has and what is missing

Already present:

- Core option definitions with labels, tooltips, types, defaults, mode, `is_code`,
  `multiline`, `gui_type`: `crates/ares-core/src/options/registry/print_config_def.rs`
  and `definitions/print_config_def.json.deflate` (882 options); G-code option fields and
  defaults are in `crates/ares-core/src/options/gcode_fields.rs`,
  `options/printer_options/gcode_source.rs` and
  `options/filament_options/gcode_source.rs`. These cover all normal options used by the
  `Presets` part, including `machine_start_gcode`, `change_filament_gcode`,
  `filament_start_gcode`, `file_start_gcode` and the other button keys.
- The tab pages/groups/rows exist as layout data in
  `web/app/src/sidebar/processLayout.ts` and `presetLayout.ts` (20 rows marked
  `code: true`, including the 16 button options and the four no-button code rows), with
  `optionFieldShared.ts`/`OptionField.tsx` rendering the multi-line editor and
  `SettingsPages.tsx`/`SettingsDialog.tsx` owning the printer/filament drafts.
- Core has reserved-tag matching inside the G-code processor
  (`crates/ares-core/src/project_slice/gcode_emit/processor/moves/tags.rs`), but only the
  tags needed while parsing moves/wipe/custom markers.

Missing for the window:

- The 155 placeholder definitions (154 unique keys; 82 specific + 73 universal) with
  their labels, tooltips and scalar/vector types, and the
  `custom_gcode_specific_placeholders()` map; none are in `print_config_def.json` (e.g.
  `layer_num`, `current_extruder`, `zhop`, `imex_mode_gcode` are absent). The map and
  definitions must be ported as one core table, with the same `coNone` filtering and
  the specific-before-universal selection order.
- The tree model (groups, subgroups, icons, the expanded `Specific for <key>` group,
  the profile-dependent `Presets` subgroups/pages and the four `OtherPresets` entries),
  the selection label/type/tooltip formatting, the insertion rule and the search
  enable/highlight/expansion rules.
- The complete reserved-keyword check: two 30-entry tag lists (`Reserved_Tags` for BBL
  vendors, `Reserved_Tags_compatible` otherwise; `GCodeProcessor.cpp:104-168`), the
  line/comment prefix scan with a maximum of five reported tags
  (`GCodeProcessor.cpp:2820-2850`), the singular/plural warning text and the
  `Reserved keywords found in <group title>` title (`Tab.cpp:4401-4420`), exposed as a
  core check for both the dialog OK path and in-place field edits.
- One dialog component wired to the 16 `code` rows that have an edit callback and to
  the IMEX mode table row (`imex_mode_gcode`). On this branch (`w29/todo832-edit-gcode-0101`
  from `origin/w8/batch10d-assemble-1231`) the IMEX mode table is not present yet; after
  the 793 branch is merged, replacing its own small G-code editor will be one small
  commit on top.
- Browser/core tests for insertion, search, selection details and the reserved-keyword
  message, plus picture pairs.

## Ares implementation (steps 3–4)

The core, the WASM worker client and the page now implement the window:

- **Core** (`crates/ares-core/src/custom_gcode.rs`, `custom_gcode/definitions.rs`,
  `custom_gcode/reserved.rs`): the 155-row table and the 16-key specific map
  (`custom_gcode_placeholders`), option nodes from the bundled `print_config_def`
  metadata with the four `OtherPresets` entries (`custom_gcode_option_placeholders`),
  preset-kind key lists (`custom_gcode_preset_option_keys`) and the
  `FullPrintConfig::defaults()` key list (`custom_gcode_full_config_default_keys`,
  `OptionDefinition::full_config_default`), the insertion rule
  (`insert_custom_gcode_placeholder(text, cursor_utf16, value)` returning
  `{ inserted, selection_start, selection_end }`, with a newline only when the caret is
  at the end and `[` / `current_extruder` selection positions in UTF-16 units), and the
  reserved-keyword check (`contains_reserved_tags`, `reserved_keyword_message`). The
  G-code processor and the check share `ReservedTagSet`.
- **WASM and client** (`crates/ares-wasm/src/custom_gcode.rs`,
  `web/packages/ares-wasm-js/src/{types,protocol,configMethods,worker}.ts`):
  `customGcodePlaceholders`, `customGcodeOptionPlaceholders`,
  `customGcodePresetOptionKeys`, `customGcodeFullConfigDefaultKeys`,
  `insertCustomGcodePlaceholder` and `customGcodeWarning`; the first four use no plater
  session.
- **Page** (`web/app/src/shell/EditGcodeDialog.tsx`, lazily loaded from `Shell.tsx`,
  `shell/editGcodeTree.ts`, `state/editGcode.ts`, `styles/editGcode.css`): one modal
  `Edit Custom G-code (<key>)` with the search field, `role="tree"` placeholder tree
  (arrow keys, Home/End, Enter, double-click, `+`; a selected group disables `+`),
  detail lines below, editor, OK/Cancel and the phone layout (list above editor, 44 px
  rows/controls). The page owns the `Presets` subgroups from `processLayout.ts` and
  `presetLayout.ts`; page options and page-less options are kept only when the key is
  in `FullPrintConfig::defaults()` or in the project settings, as
  `PresetBundle::full_config` holds them (`PresetBundle.cpp:5535-5536`). The 16 rows
  with an edit callback get the `Edit Custom G-code` button before their field
  (`OptionsGroup.cpp:124-130`); OK writes the value and then runs the reserved-keyword
  check, and an in-place field edit runs the same check after its write
  (`Tab.cpp:4401-4420, 4446-4458`). The warning is the `MessageDialog` alertdialog with
  the `Reserved keywords found in <group title>` label and `pre-wrap` text. Project
  printer settings stay read-only for normal fields, but the edit dialog writes the
  project printer draft through `setPrinterOverride`.
- **Vendor list check**: `GCodeProcessor::s_IsBBLPrinter` is set for a slice in
  `GCode.cpp:2893` and `Print.cpp:5825,5875`, and for preview-only G-code in
  `Plater.cpp:18322`; the custom-G-code check does not read that static at all — it uses
  `wxGetApp().preset_bundle->is_bbl_vendor()` (`Tab.cpp:4404`). The page passes
  `printerPanel.bbl`, which is `PresetBundle::is_bbl_vendor` from the printer model's
  vendor (`state/printer.ts:43-44`, also filled from the project's printer without a
  preset selection).
- **Presets comparison**: the original v2.5.5 search screenshots
  (`~/ares-evidence/w36/todo668/w29-832-presets-orig/screenshots/orig-{print,filament,printer}.png`)
  show `Print settings > Quality > layer_height`,
  `Filament settings > Advanced > filament_start_gcode` and
  `Printer settings > Machine G-code > machine_start_gcode`; the extra screenshots show
  `filament_extruder_variant` under `Filament settings` and `bed_custom_texture` under
  `Printer settings`, while `inherits` (not in `full_config`) is absent. The page test
  `Presets tree has one page from each preset group and appends options without a page`
  checks the same pages and page-less options (`enforce_support_layers`,
  `filament_extruder_variant[]`, `bed_custom_texture`) and writes
  `target/web-e2e/edit-gcode/presets-{print,filament,printer}-settings.png`.
- **Processor regression** (pinned v2.5.5, CPUs 4–7, `ARES_REQUIRE_ORCA=1`):
  `print_estimated_stats` 3/3 pass — time-cost actual `normal_time` 7990.792182361316 s
  vs native 7990.79218 s and unused-filament 5695.553110256299 s vs 5695.55311 s, with
  prepare time and totals bit-equal after the probe's f32 projection;
  `gcode_moves_oracle` 7/7 pass (slicer TIME totals 533.355124–534.355124 s on the
  six small fixtures and 5695.553110 s on `ksr_fdmtest_v4`);
  `runner::vgcode_heights_widths::native_segment_heights_widths_bits` 1/1 pass;
  `runner::wipe_tags` 5/5 pass (normal times 154.7821685641067–154.7821690353341 s
  against native 154.782169 s).
- **Remaining gap**: the IMEX mode table's small editor is still its own control on
  this branch; when the 793 branch merges, replacing it with this dialog for
  `imex_mode_gcode` is one small commit on top. `ParamType::FilamentVector` remains
  latent (no current definition uses it), matching the original.
