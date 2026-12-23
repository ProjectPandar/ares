# A plate's filament orders and grouping after a filament is added, deleted or merged

## Source boundary

OrcaSlicer 40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19. Paths are relative to `src/slic3r/GUI/`.

**Add** (`Sidebar::add_custom_filament`, `Plater.cpp:5940-6029`; Add Mixed, `:5130-5131`) runs two steps on every plate:

1. `PartPlate::on_filament_added` (`PartPlate.cpp:5901-5928`) appends to the maps the plate holds: `filament_map` gets 1,
   `filament_nozzle_map` gets 0, and `filament_volume_map` gets the first extruder's `nozzle_volume_type`, where Hybrid
   counts as Standard.
2. `Plater::on_filament_count_change` (`Plater.cpp:21437-21456`):
   - `set_filament_count` (`PartPlate.cpp:5883-5899`) resizes the maps to the new count, filling with 1, 0 and Standard;
   - `update_first_layer_print_sequence` (`PartPlate.cpp:5683-5724`) resizes the orders.

**The order resize**, for a new count `n`:

- An order longer than `n` loses every filament above `n`.
- An order shorter than `n` is filled with `size + 1 ..= n`. The fill starts at the order's length, not at its highest
  filament, so `3 1` becomes `3 1 3 4` for `n` = 4.
- Another layer range does both in one call (two `if`s, `:5690-5699`). The first layer does one or the other
  (`else if`, `:5713-5723`). For `n` = 4, `5 6 1 2 3` becomes `1 2 3 4` in a range and `1 2 3` on the first layer.
- A first-layer order that is empty or starts with 0 is left alone (`:5711`).

**Delete and Merge** (`Sidebar::delete_filament`, `Plater.cpp:5839-5896`; Merge is `change_filament`, `:5897-5929`, which
calls it with a replacement) run `PartPlate::on_filament_deleted` (`PartPlate.cpp:5930-5954`) on every plate:

- each map drops the deleted filament's entry when it has one;
- each order drops the deleted filament, and every higher filament moves down by one
  (`update_first_layer_print_sequence_when_delete_filament`, `:5726-5752`), with the same exception for the first layer.

`Plater::on_filaments_delete` (`Plater.cpp:21458-21521`) follows. Its own call of the order update is commented out
(`:21464-21469`), and nothing in it calls `on_filament_count_change`. So a delete never resizes an order or a map: a
short order stays short. Merge does not add the replacement to an order.

The plate's `filament_map_mode` is not changed by any of these.

**Project config.** `first_layer_print_sequence`, `other_layers_print_sequence` and `other_layers_print_sequence_nums`
are plate settings. They are not project options (`s_project_options`, `libslic3r/PresetBundle.cpp:125-170`), and no
function in `src/slic3r` or `src/libslic3r` writes them outside a plate's config.

**The file.** A plate's maps are stored as `filament_maps` and `filament_volume_maps`
(`libslic3r/Format/bbs_3mf.cpp:388-389`, `:4683-4710`, `:8512-8535`). `filament_nozzle_map` is not stored for a plate.

## Current Ares shell

- `Project::remap_slot_references` (`project/domain/slot_references.rs`) updates the keys of a **loaded** plate.
  - Add appends the new filament to an order, whatever the order's length.
  - It looks for `filament_volume_map` and `filament_nozzle_map`, which no file holds, so a loaded plate's volume map
    never changes.
- The orders and the grouping set in a plate's dialogs (`PlateSequences`, `PlateGrouping`) are never updated. They are
  written over the loaded keys, so the dialog, the slice and Save keep the old filaments.
- `Project::apply_slot_options` (`project/domain/slot_options.rs`) also rewrites the project config's orders.

## Included behaviour

1. **Orders** follow the rules above on Add, Add Mixed, Delete and Merge, for loaded orders and for orders set in the
   dialog, on every plate.
2. **Grouping** follows them too: the map set in the dialog, and a loaded plate's `filament_maps` and
   `filament_volume_maps`. The mode stays.
3. **The project config's orders are left as they are.** See the decision below.
4. **Undo.** A slot edit takes no snapshot (`web-undo-snapshot-model-plates.md`). A snapshot holds each plate's orders and
   grouping, so an undo puts them back as they were saved.
5. **The saved preset lists.** `different_settings_to_system`, `inherits_group` and
   `compatible_machine_expression_group` hold the process, each filament and the printer;
   `compatible_process_expression_group` holds each filament. `full_fff_config` rebuilds them from the presets in use
   (`libslic3r/PresetBundle.cpp:5655-5840`). With their old length, OrcaSlicer reads the printer's
   entry at the wrong place and drops the project's changes to the printer. An edit moves each filament's entry with its
   slot, and a new slot gets the entry of the slot whose preset it copies.

## Decisions

- **A physical filament added before a mixed one keeps its present rule.** Upstream appends to the orders and maps
  without renumbering, although the mixed filaments move up by one. By the decision of 2026-11-23
  (`web-physical-filament-slots.md`, "keep references attached to their slots") Ares moves each reference with its slot
  and adds the new filament's own entry. This now also holds for orders and maps set in the dialogs. With filament 3
  mixed, `3 1 2` becomes `4 1 2 3`, where upstream leaves `3 1 2 4`.
- **The project config's orders are no longer rewritten.** The specification of the slot edits names the orders "on every
  affected plate" and lists only the support filaments as project settings to update; no reason for the project's orders
  is recorded. The GUI never reads those keys from a project. A project written by other means can hold an order there
  and none on its plate, and the command line does slice with it. After a Delete, such an order keeps its old numbers in
  Ares, and Native OrcaSlicer slices the saved file in the same way.

## Deferred

The other callers of `on_filament_count_change`:

| Caller | In the web |
|---|---|
| Printer change: `TabPrinter::extruders_count_changed` (`Tab.cpp:5866-5892`) through `MainFrame.cpp:4445-4447`; it also clears each plate's map below two extruders (`PartPlate::on_extruder_count_changed`, `PartPlate.cpp:5869-5881`) | The action exists. It resizes the preset selection's filaments, not the session's slots, and leaves the plates as they are. |
| Preset reload: `GUI_App::load_current_presets` (`GUI_App.cpp:9512-9515`), after a project or configuration load and after the wizard | Printer and process selection exist, with the same limit. |
| Project load: `Plater.cpp:9741`, and `:9387` for a geometry-only import that needs more filaments | Opening a project exists. A short order is kept as loaded, where upstream fills it on load. |
| AMS sync: `Plater.cpp:6443` | The Hub sync exists (`web/app/src/state/hubAms.ts`). It replaces the preset selection's filaments, is refused after a slot edit, and leaves the plates as they are. |
| Startup: `MainFrame.cpp:1655` | No plate holds an order yet. |

## Verification

The expected orders and maps are worked out from the cited lines, with three filaments before the edit:

| Before | Edit | First layer | A range's order |
|---|---|---|---|
| `3 1 2` | Add | `3 1 2 4` | `3 1 2 4` |
| `3 1 2` | Delete 1 | `2 1` | `2 1` |
| `3 1 2` | Delete 2 | `2 1` | `2 1` |
| `3 1 2` | Merge 1 into 3 | `2 1` | `2 1` |
| `3 1` | Add | `3 1 3 4` | `3 1 3 4` |
| `3 1` | Delete 1 | `2` | `2` |
| `5 6 1 2 3` | Add | `1 2 3` | `1 2 3 4` |
| `0 3 1` | Delete 1 | `0 3 1` | |

| Map before | Add | Delete 1 |
|---|---|---|
| `filament_maps` `2 1 1` | `2 1 1 1` | `1 1` |
| `filament_maps` `2` | `2 1 1 1` | empty |
| `filament_volume_maps` `1 0 1`, first extruder Standard or Hybrid | `1 0 1 0` | `0 1` |
| `filament_volume_maps` `1 0 1`, first extruder High Flow | `1 0 1 1` | `0 1` |

- **Core API.** `crates/ares-core/tests/plater_plate_filament_edits.rs` checks both tables through `PlaterSession`, for
  loaded and for dialog-set values.
- **Native.** `crates/ares-cli/tests/orca_parity/plater_plate_filament_edits.rs` saves the project after an edit. Native
  OrcaSlicer and Ares slice that file and must agree, and Native's first layer must use the filaments in the expected
  order. The rewritten list itself has no Native reference, because the command line has no slot edit.
  - `3 1 2`, Delete 1: the saved `2 1` prints filament 2 first.
  - `3 1`, Add: the saved `3 1 3 4` does not list filament 2, which the plate uses. `apply_first_layer_order`
    (`libslic3r/GCode/ToolOrdering.cpp:618-634`) then compares 2 as equal to every other filament. `std::sort` has no
    defined result for such a comparison; for a list this short, libstdc++ runs an insertion sort, which moves only 3 to
    the front: 3, 1, 2. Ares runs the same insertion sort.
- **Browser.** `web/e2e/plateFilamentSlotEdits.spec.ts` sets an order in Plate Settings, deletes, adds and merges
  filaments in the sidebar, and checks the dialog, the saved project and the G-code against Native on the saved file. The
  project keeps one thumbnail size, because the command line's refresh spells a list of sizes differently
  (`web-physical-filament-slots.md`).
