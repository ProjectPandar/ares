# Web plater: nozzle count seed, sidebar badge and "Set nozzle count"

## Problem

On an H2C the OrcaSlicer sidebar titles each extruder card with its physical nozzle count, "Right Nozzle (6)",
and the edit button opens "Set nozzle count". The browser shows neither. It also slices and saves
`extruder_nozzle_stats` as `[]`, while the plater holds a seeded value for every printer:

| Native GUI session | `extruder_nozzle_stats` the plater saves |
|---|---|
| A2L or P1S project open | `["Standard#1"]` |
| H2C 0.4 project open | `["Standard#1","Standard#6"]` |
| H2C, right card edit, count 3, Confirm | `["Standard#1","Standard#3"]` |
| the 1/3 project reopened | `["Standard#1","Standard#6"]` |

The value matters beyond the config block: it is the inventory the H2C Auto grouping uses
(`ToolOrdering.cpp:1506-1526`, `build_nozzle_groups`), which core already consumes.

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- **Storage.** `extruder_nozzle_stats` (`PrintConfig.cpp:6338-6343`, `coStrings`) holds one `|`-joined
  `<volume type>#<count>` list per extruder. Parsing is `get_extruder_nozzle_stats` (`PrintConfig.cpp:937-973`) and
  writing, in volume-type order, is `save_extruder_nozzle_stats_to_string` (`:975-989`). The key is not a printer
  preset option (`s_Preset_printer_options`, `Preset.cpp:1604`): a preset switch or a project open rebuilds the
  edited printer config without it.
- **Seed.** `TabPrinter::on_preset_loaded` (`Tab.cpp:6434`) runs on every printer preset load. When the edited config
  has no stats, it calls `seedExtruderNozzleStats` (`Tab.cpp:6512-6520`, `Widgets/MultiNozzleSync.cpp:283-305`). Each
  extruder gets `extruder_max_nozzle_count[e]` nozzles, or 1 for nil, of its `nozzle_volume_type`, with Hybrid seeded
  as Standard. The seed has no multi-nozzle check.
- **Badge.** `updateNozzleCountDisplay` (`MultiNozzleSync.cpp:262-281`) shows the count only when some
  `extruder_max_nozzle_count` entry is above 1 and not nil. The count is the selected type's own count, or for Hybrid
  the extruder's total (`getExtruderNozzleCountTotal`). `Sidebar::set_extruder_nozzle_count` (`Plater.cpp:6622-6633`)
  writes it to the card, and `HoverLabel::SetCount` (`Plater.cpp:680-695`) prints "(n)" and the edit button, or
  hides both for -1. `enable_nozzle_count_edit` (`Plater.cpp:6635-6641`, called at `Tab.cpp:6516-6517`) enables the
  edit button only under the same condition.
- **Dialog.** `manuallySetNozzleCount` (`MultiNozzleSync.cpp:319-357`) opens `ManualNozzleCountDialog`
  (`MultiNozzleSync.cpp:105-210`):
  - Title "Set nozzle count" and the label "Please set nozzle count".
  - One read-only choice per shown type, Standard, High Flow, then E3D High Flow, each offering 0 to the extruder's
    maximum (`:125-152`). A type shows when it is the extruder's type, or when the extruder is Hybrid and the type is
    among `get_extruder_supported_nozzle_volume_types` (`PrintConfig.cpp:840-858`), with an empty set meaning all.
  - Each choice starts at that type's current count.
  - `force_no_zero` holds for a Hybrid extruder, or when the other extruder's total is 0 (`:339-341`).
  - On each choice change the total (`GetNozzleCount(nvtHybrid)`, `:200-210`) is checked (`:158-177`):
    - 0 with `force_no_zero` shows "Error: Can not set both nozzle count to zero.";
    - above the maximum shows "Error: Nozzle count can not exceed %d.";
    - either error disables Confirm;
    - a total in 1 to the maximum clears a shown error and enables Confirm again.
  - The only button is Confirm (`:186-188`); closing the dialog changes nothing.
  - Confirm writes the type's count, clearing the extruder's map first. For Hybrid it writes Standard (clearing),
    then High Flow and E3D High Flow, a missing choice writing 0 (`:344-353`, `setExtruderNozzleCount`, `:214-238`).
  - It then refreshes the badge and the plater.
- **Hybrid flow.** `update_extruder_variant` (`Plater.cpp:4045-4064`) offers Hybrid in an extruder's flow combo when
  its `extruder_max_nozzle_count` entry is above 1 and not nil, besides the types its variant list names.
- **Flow switch.** `TabPrinter::set_extruder_volume_type` (`Tab.cpp:8678-8690`) calls `onNozzleVolumeTypeSwitch`
  (`MultiNozzleSync.cpp:307-317`). A switch to a non-Hybrid type moves the extruder's total to that type, clearing
  the map. A switch to Hybrid keeps the map. `s_nozzle_stats_from_machine` is only set by device sync.

## Destination

- **Core**, new `crates/ares-core/src/plater/nozzle_stats.rs`:
  - A session field `nozzle_stats` holding the edited printer's per-extruder map, which replaces the stats key in
    the project raw settings wherever `purge_mode` is applied (`plater/save.rs`, `project_slice/profile_entry.rs`,
    `project_slice/state.rs`, through `edit_state.rs`).
  - Methods:
    - `seed_nozzle_stats(printer)` ports `seedExtruderNozzleStats`. The app calls it on every printer load, beside
      `sync_purge_mode` (`updatePrinterPanel`, which also runs after a project open: the open rebuilds the edited
      config without the key). A session that replaces the held one for the same file inherits the stats, as it
      inherits the purge mode, because the GUI loads no printer there.
    - `nozzle_count_dialog(extruder)` returns the shown types, maximum, current counts and `force_no_zero`.
    - `set_nozzle_counts(extruder, counts)` ports Confirm.
    - `switch_nozzle_volume(extruder, type)` ports the flow switch.
    - `nozzle_badges()` ports `updateNozzleCountDisplay` for both extruders.
  - Parsing and writing reuse `nozzle_inventory::parse_nozzle_counts` and port `save_extruder_nozzle_stats_to_string`.
- **WASM**, `crates/ares-wasm/src/plater/`: bindings beside `purge_mode.rs`, typed JSON in and out.
- **Web**, `web/app/src/sidebar/ExtruderGroups.tsx` and a new `NozzleCountDialog.tsx`:
  - each card's legend renders "(n)" and the edit button from `nozzle_badges()`;
  - the dialog renders the core model and validates through it;
  - the flow select offers Hybrid under the `Plater.cpp:4045-4064` condition and calls the core switch.
  The app adds no stats logic of its own.

## Included

- The seed on every printer load and project open in the app, for every printer.
- The H2C badge and dialog, with both errors and Confirm gating.
- The Hybrid flow entry, the non-Hybrid flow carry-over and the Hybrid keep.
- The stats in the slice config and in the saved project, including a head the dialog set to zero.

## Deferred

- Device sync (`s_nozzle_stats_from_machine`, `Plater.cpp:14675-14700`) and the sync dialogs: the web has no device.
- `sliceWithProfiles` and the other stateless slice entries, and a `PlaterSession` an API caller drives without a
  printer load: they have no printer load to hook, so they slice the project's own value.

## Verification

Native measurements: a GUI run on the H2C fixture and GUI saves of A2L, P1S and H2C sessions, as in the table above. The
command line keeps a saved value on reload (`--export-settings`): 1/3 stays 1/3, and 1/6 stays 1/6.

**Seeded H2C TPU in Auto.** Seeding gives every H2C session a detailed inventory. The filament-group port compares
that shape with Native: `detailed_inventory_tpu_seeded_six_matches_native` and
`detailed_inventory_tpu_left_zero_matches_native`, runner `filament_group_h2c_auto_flush`, both lanes. On this
slice's base both cases and `detailed_inventory_tpu_right_one_matches_native` pass in both lanes. Native slices
each shape, and core matches it.

**References take the seed from the probe.** The preset-select probe (`tools/chain-probe/preset-select.patch`) does
not run the Tab hook, so its captures hold `[]`. The probe calls the upstream `GUI::seedExtruderNozzleStats` under
the hook's own guard (`Tab.cpp:6518-6520`) wherever the GUI runs `TabPrinter::on_preset_loaded`:

- after `load_presets`;
- after `load_config_model`;
- after `wizard`;
- after a printer pick in `select`.

The function is forward-declared, like `sync_loaded_project_filament_config`, so `Preset.cpp`, which includes the
header, gains no GUI dependency. The hook is the GUI app's printer tab, not `PresetBundle`, so it runs only when
the request sets `printer_tab`. The web oracle (`presetSelectOracle.ts`) sets it, because the browser models the app.
The `project_preset_selection` tests do not: they observe `PresetBundle` alone, as core's selection API does, and
their GUI-open comparisons and edited-equals-selected checks stay as they are. The probe is rebuilt from the recipe
and ships with the next release oracle rebuild. No test substitutes a line. Each reference reaches the GUI value
through its route:

| Reference route | Specs | Change |
|---|---|---|
| Plater export of a probe capture (`platerExport`, `switchedPlaterExport`, `withGuiConfig`) | importedProjectRefresh, flushingVolumesDialog, physicalFilamentSlots, slotColourPicker, processExtruderSwitch, colorChange, slice, j1ThumbnailsComposite, openedProjectFilamentVariants | none: the capture carries the seed, and the command line keeps it |
| The same export after a sidebar flow switch | dualExtruder | the test's edits add the switched head's stats, `["Standard#1","High Flow#1"]`, beside its `nozzle_volume_type`: the GUI's switch carries the count over (`Tab.cpp:8678-8690`, `MultiNozzleSync.cpp:307-317`), and the probe makes no switch |
| Native on the browser's saved project (`runParityNextest`, `savedGuiConfigLines`, the extruder-clip restore probe) | sessionPresetRefresh, plateFilamentGrouping, sidebarFilamentGrouping, ksrProject, configRoundTrip, layerTicks, plateFilamentSequence, sessionToolChangeRemapOnce, colourBrush, colourPainting, mixedFilamentAdd, mixedFilamentEdit, undoSlotEdits, undoExtruderAboveCount | none: the save carries the seed, and the reopened capture seeds the same value |
| Command line on the opened 3MF with a probe capture (`orcaPlate(…, opened)`, `withGuiProjectOptions`) | multiPlate, plateDeleteInstance, plateDeleteObject, plateInstances, plateMirror, plateMove, plateNumberOfInstances, platePlateDeleteAll, plateRotate, plateScale, plateScaleToFit, plateScaleToFitCircle, firstRunProjectOpen, objectFrequentSettings | `withGuiProjectOptions` copies `extruder_nozzle_stats` from the capture, beside the flush keys it copies today |
| `--load-settings` on a 3MF and an STL with the session's selected presets | presetSlice | the 3MF reference takes `extruder_nozzle_stats` from the session's probe capture, as it takes `curr_bed_type`; the STL reference passes the capture's value as `--extruder-nozzle-stats`, as it passes `--curr-bed-type` |
| Stateless entries, or a `PlaterSession` the test drives without a printer load | clipperBridgeAtan2, organicBranchCircle, polyholeSincos, profileSlice, rippleFuzzySin, tpmsFkFieldTrig; platerSession, planarCut, planarCutDowel, planarCutPlug, planarCutConnectorList, planarCutDowelSave, planarCutPlugSave, planarCutPlugSnap, planarCutSnap, planarCutSnapSave, planarCutTiltedDowel, planarCutTiltedPlug, planarCutDovetail, planarCutDovetailGrooves, planarCutDowelRotation, planarCutHorizontalDowelShapes, planarCutPlugRotation, planarCutSnapRotation, platerAlignBack, platerAlignCenter, platerAlignCenterZDistributeZ, platerAlignFront, platerAlignLeftRight, platerAlignToPlate, platerAlignZ, platerCenter, platerCenterMulti, platerDistribute, platerDrop, platerSplit | none: no printer load seeds (deferred above), and both sides slice the project's value |
| App slices compared on chosen lines or moves | bedDefault, multiExtruderVariant, randomSeamPlacement, wipeTowerFilletSampling | none: the compared lines do not include the stats |

The failing-first run after the core seed confirms this list. A spec outside it that fails is reported as a sizing
miss, not patched.

Failing first, `web/e2e/nozzleCount.spec.ts`, H2C fixture `tests/parity/h2c-auto-flush-hybrid/control.3mf`, whose
project settings and mesh are those of the GUI run's project. Its `nozzle_volume_type` has an entry per extruder; a
project with one entry opens no right dialog (`manuallySetNozzleCount`, MultiNozzleSync.cpp:336-339):

1. The opened project's cards read "Left Nozzle (1)" and "Right Nozzle (6)". A P1S project shows no count.
2. The right edit opens "Set nozzle count" with one Standard choice offering 0 to 6, at 6.
3. Confirm 0 on the left card is accepted, since the right card still has nozzles: "Left Nozzle (0)". The right
   dialog then shows the zero error for 0 and disables Confirm. Closing it keeps "Right Nozzle (6)".
4. Confirm 3 on the right card shows "Right Nozzle (3)". Save writes `["Standard#1","Standard#3"]`, and reopening
   the saved project shows 6 again.
5. The 1/3 session's slice equals the Native slice of the plater export, whole G-code. That export is the probe's
   seeded capture with the dialog's result, as Save writes it (Native: the GUI's `right-3` save).
6. Switching the right flow from Standard to High Flow keeps "Right Nozzle (6)", and Save writes
   `["Standard#1","High Flow#6"]`.
7. Switching that card to Hybrid keeps "(6)", the total. Its dialog shows Standard at 0 and High Flow at 6; E3D
   High Flow is not a supported variant. Standard 2 shows "Error: Nozzle count can not exceed 6." and disables
   Confirm. High Flow 4 clears the error, and Confirm writes `Standard#2|High Flow#4|E3D High Flow#0`. Switching back
   to Standard writes `Standard#6`.
8. Confirm 0 on the left card while the right card keeps 6. The session slices with that inventory, and its whole
   G-code equals the Native slice of the plater export holding `["Standard#0","Standard#6"]`. The same Auto grouping
   core path is compared with Native for `[0,3]`, `[0,6]` and TPU `[0,6]` in the filament-group port. This step
   proves the browser hands the dialog's live state to the slice.

A second Native GUI run measured steps 3, 6, 7 and 8 on the same project, saving after each: `High Flow#6`; the
Hybrid text above; `["Standard#0","Standard#6"]` after the left Confirm and the switch back; and the same text after
the closed zero-error dialog.

The app specs in the first five rows print the seeded stats on both sides once their route is as in the table. They run once together at the end.

The probe change alters the CI oracle image key (`scripts/ci/oracle-variant-key.sh` hashes `tools/chain-probe/`), so the
image is rebuilt and its digest pinned with the release that carries this change. Until then CI captures hold `[]`.

The four new package modules, `nozzleCount`, `platerNozzleCount`, `workerNozzleCount` and `workerProjectOptions`, are
listed in `package.spec.ts` `PACKED_FILES`.

## Failure modes

1. **The seed runs only for multi-nozzle printers.** The P1S config line in every existing comparison fails.
2. **A project's saved stats survive the open.** Step 4's reopen reads 3.
3. **Hybrid commits only the shown types.** Upstream writes all three entries, so the saved text differs.
4. **The flow switch drops the count.** A Standard to High Flow switch on the right card must read
   `High Flow#6`, not `High Flow#1` or a reseed.
5. **The dialog validates in TS.** The error texts and gating come from core, so the app cannot drift.
6. **A reference skips the flow switch.** An export that edits `nozzle_volume_type` but keeps the seeded stats is a
   project the GUI never saves: dualExtruder's whole G-code then differs in the `extruder_nozzle_stats` line.
