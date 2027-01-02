# Web create and export presets

Source: OrcaSlicer 2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`) `slic3r/GUI/CreatePresetsDialog.cpp/.hpp` (5191 lines), callers `Plater.cpp:3697,15226,15239`, `MainFrame.cpp:4012`, `Preset.cpp:3353-3452,3496-3650`, `PresetBundle.cpp:2588-2905,9554-9632`, and the import parser already in `profiles/import.rs`. The full rule table is in the worker table; this document records the implementation boundary and deliberate deviations.

## Boundary

- Core (`ares-core::profiles`) owns all rules: filament create validation/name/id, choice lists and printer/nozzle sorting, preset cloning (`clone_presets_for_filament`, later printer/process clones), generated process template values, printable area and printer fields, export sanitization and package bytes. The browser only renders dialogs and supplies user input, a single download, and the local timestamp.
- W1's store is the only browser store: `savePresetDocuments` (localStorage) and `importFiles`/`parsePresetBundle` (IndexedDB imported bundles, catalog imports). `web/app/src/state/presetBatch.ts` is the multi-document action built from those calls: one transaction-like commit for all documents of a create action, one catalog sync, one selection refresh; either all documents are stored or none. W1 signatures stay unchanged.
- Web dialogs reuse W1 Save As/Delete/editor (`SaveFilamentDialog`, `SaveProcessDialog`, `SettingsDialog`) and add Create Filament, Create Printer/Nozzle, Edit Filament/Add Preset and Export Bundles screens. Success uses the original dialog text (`CreatePresetsDialog.cpp:3525-3598`), with a Printer Setting action only once W1's printer editor exists.
- Template presets (`resources/profiles_template/Template`, 56 KB) ship through `@ares-slicer/profiles` (`loadVendorJson`), not inside WASM.
- The core clock is a parameter; the browser passes local time formatted as the original `%Y_%m_%d_%H_%M_%S`.

## Deliberate upstream quirks kept

- `get_filament_id` matches an existing filament name with `substr(0, index_at - 1)` (it removes the character before `@`); ids are `P` + MD5 prefix 7, collision retry appends the timestamp.
- Printer create filament/process existence checks use `alias + " @ " + printer` for filaments but `alias + " @" + printer` for processes (`CreatePresetsDialog.cpp:2860-2875`).
- Clone names use `" @"` with no space after `@`; `clone_presets_for_printer` replaces `/` in the template prefix with `-`.
- `generate_process_presets_data` mutates only the listed line widths/height and shell/wall counts with the original `max(constant, ceil(constant*0.4/nozzle))` formulas.

## Deferred / out of scope

- Bed model/texture uploads and the bed-shape dialog (`BedShapeDialog.cpp`: rectangle/circle/STL) are slice 8 after W1 TODO 719 step B. Until then B3/D8 inputs and the "Include custom bed texture and model" checkbox are hidden; bundle `printer_asset` is documented but not written.
- Cloud/network versions (`NetworkAgent` bundle_id/version, cloud delete settings), folder chooser/clear-folder/time-suffix overwrite, multiple downloads and native wx layout are out. The browser downloads once; multiple bundle files from one export are one outer zip named `Printer config bundles.zip` / `Filament bundles.zip`; a single bundle keeps its original name.
- Imported bundle manifest arrays are not preserved on rewrite; the original unpacks the bundle and keeps metadata only. Bed assets become relevant in slice 8.

## Slice 1 (filament create core)

`profiles/project_selection/preset_create.rs` ports `FilamentCreateInput` validation/messages (`:1131-1202`), `filament_create_name`, `filament_create_id` (`:548-619`), `filament_create_choices` (base current filament and per-printer choices, visible-printer and nozzle sorting, `:1001-1628`), and `clone_presets_for_filament` (`Preset.cpp:3426-3452`, `clone_presets` `:3353-3404`). It generates documents through W1's existing `preset_save_as_with_options` diff/serializer with `detach=true`, then sets the computed `filament_id`; failures are returned before any document is emitted unless `force_rewritten` is set. `tools/chain-probe/create-presets.nix` compiles the original helpers and `Preset.cpp` functions for the oracle.

## Slice 2 (browser Create Filament and batch commit)

`web/app/src/sidebar/CreateFilamentDialog.tsx` renders A's seven fields and both base modes from core `filamentCreateChoices`; submit calls `filamentCreatePlan`, `filamentCreateId` (browser local timestamp), then `cloneFilamentPresets`; alias and overwrite prompts mirror the original messages; success is the original "Filament Created Successfully" dialog with the temperature/volumetric-speed hint. `web/app/src/state/presetBatch.ts` is the single batch commit beside W1's store: it parses/validates all generated documents, stores them through W1 `savePresetDocuments`, adds/replaces them in one catalog pass and one `loadPresetBundle`, restores storage on failure, and calls W1's new `adoptCreatedPresets` so later delete/Save As sees the same documents. W1 signatures are unchanged. Bed inputs/checkbox stay hidden (slice 8).

## Slice 3 (printer/nozzle creation and edit grouping core)

`preset_create/printer.rs` ports `printer_create_plan` (`create printer`/`create nozzle`, nozzle validation/normalization, printable-area rectangle check, system-preset refusal message and available nozzles, printable-area/height fields), `generate_process_presets_data` using the original float32 ceiling formulas, `create_printer_presets` (filament/process/printer clone order, per-template `filament_id`, `compatible_printers`, duplicate failures/force rewrite, printer `printer_model`/`printer_variant`/`nozzle_diameter`) and `preset_create/edit.rs` groups user filament presets of one `filament_id` by printer for the Edit Filament tree. Template presets ship as an extra `@ares-slicer/profiles` vendor module `Template` (not inside WASM); W1/other browser changes are slice 4/5.

## Slice 1 review corrections

- Offered filaments follow `get_all_filament_presets`: all user presets, system presets only when installed (`PresetNameContext.installed` with renamed_from), both only with a non-empty, non-`"null"` `filament_id`; the type list keeps every loaded preset with such an id. One choice is emitted per bare name (grouped rows by `filament_id`), sorted case-insensitively by label (original unordered_map order).
- `get_filament_presets_by_machine` falls back to the preset's own type when `inherits` is missing.
- Sorting uses `sort_printer_by_nozzle`'s `" nozzle"` reader with 0 for unknown and distance `abs(value-0.4)`; filtering uses `get_printer_nozzle_diameter` where a missing space/bracket leaves the whole text. Both readers are separate.
- Alias existence checks every loaded filament alias (root filament alias is the trimmed text before `@`, child alias is its bare name), including system presets.
- `get_filament_id` searches the generated all-vendor filament table (`FILAMENT_ID_TABLE`, 75,988 bytes JSON, 1531 unique entries from `@ares-slicer/profiles`) plus user catalog presets, compares UTF-8 bytes before `@` minus one byte, and takes retry timestamps from a closure (`filament_create_id_step` for the WASM browser loop). Core has no clock.
- Clone results are per row in order (`rows`: document or taken name or skipped), tracking names created earlier in the same request; duplicate clone names keep the last forced rewrite.
- Trim uses ASCII whitespace only, matching `boost::trim`.


## Shared preset load rules (review corrections)

- `Catalog::effective_id` (`profiles/catalog/effective.rs`) is the one filament id reader: the last system preset in the chain decides, so system children keep their own id or their parent's, and a user child inherits its parent's id (`Preset.cpp:1907-1909`). `collection/load.rs` stores it in every `PresetRecord.filament_id`; AMS sync and preset creation read that value.
- A user root filament (`Scope::User`, `ProfileKind::Filament`, empty `inherits`) with an empty `compatible_printers` list takes the text after the first `@` of its name as its single compatible printer when the document enters the catalog (`profiles/catalog/store.rs`, `Preset.cpp:1939-1950`). A name without `@`, a trailing `@`, and a preset with a parent are left unchanged. Filtering, pickers and preset creation see the same compatibility.

## Mixed nozzle-case printer lists

The original filter `get_printer_nozzle_diameter` ignores case, so printer names
with a capital ` Nozzle` (for example `Chuanying X1 0.4 Nozzle`) pass, but
`sort_printer_by_nozzle` looks only for the lowercase ` nozzle` and falls back
to comparing names when either side lacks it. The comparison function is then
not a valid total order, so the original's result depends on hash order. Ares
therefore keeps capital-nozzle names before lower-case nozzle names, then sorts
by name; the parity test compares such mixed lists as sets and every other
printer list in exact order.

## Slice 2 review corrections

- Vendors and blocked key codes come from core `filamentCreateChoices`; the dialog only renders them. Changing the type or base choice clears the previous rows, and copy mode starts each printer with an empty selection: a ticked box without a chosen preset is not a selection.
- `createFilamentFlow.ts` is the single flow (`createFilament`): alias question, one id calculation (`FILAMENT_ID_TABLE` plus timestamp retry), then each row is cloned and its own overwrite question answered before the next row; all generated documents commit together at the end and the success dialog follows even when every row was declined.
- The entry point is the Custom Filaments tab of the filament guide dialog (`FilamentDialog`), which lists own filaments from core `update_custom_filaments` and opens Create Filament through Create New; the sidebar title row no longer has the extra "+".
- Custom vendor and serial inputs filter the core blocked key codes on keydown (Tab stays normal navigation; pasted text is kept). `localTimestamp` lives beside the create flow, and the plan request field is named `request` like the clone request.

## Create Printer/Nozzle browser dialog

`CreatePrinterDialog` uses core `printerCreateOptions`, `printerCreateChoices`, `printerCreatePlan` and `createPrinterPresets`; the page only renders the two pages, calls the core plan for Next, and commits every generated filament/process/printer document through `presetBatch.ts` in one pass. Template presets come from the `Template` vendor module generated by `@ares-slicer/profiles`. Bed shape/texture/model inputs stay out until slice 8.
