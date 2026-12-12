# Web undo snapshot: the model and the plates

An undo snapshot holds the `Model` and the `PartPlateList` with the selection, as upstream's does. No slot edit is
an undo step, and undo and redo leave the slots, their options and the colour counter as they are.

## Source boundary

OrcaSlicer v2.5.0 `40ecc66f7`. Paths are relative to `src/slic3r/`.

- **What a snapshot saves.** `UndoRedo::StackImpl::take_snapshot` (`Utils/UndoRedo.cpp:937-981`) saves:
  - the `Model` (`:951`);
  - the `Selection` (`:952-957`);
  - the `GLGizmosManager` (`:958`);
  - the `PartPlateList` (`:961`);
  - then the `SnapshotData` (`:964`; `Utils/UndoRedo.hpp:56-72`).

  It saves no `DynamicPrintConfig`, no `PresetBundle` and no `project_config`.
- **The plater's side.** `Plater::priv::take_snapshot` (`GUI/Plater.cpp:15269-15341`):
  - fills the `SnapshotData` (`:15277-15296`);
  - copies `wipe_tower_x/y` into `model.wipe_tower` (`:15298-15315`);
  - calls the stack (`:15320`).
- **What undo puts back.** `Plater::priv::undo_redo_to` (`GUI/Plater.cpp:15415-15554`) loads the snapshot
  (`:15477-15480`; `StackImpl::load_snapshot`, `Utils/UndoRedo.cpp:1009`).
  - From `project_config` it writes back only `wipe_tower_x/y` (`:15495-15536`).
  - `update_after_undo_redo` (`:15556-15592`) refreshes the views and touches no config.
- **A plate's saved state.** `PartPlateList::serialize` (`GUI/PartPlate.hpp:1127-1132`) saves each `PartPlate`
  (`:736-761`): its geometry and flags, its instances and its `m_config`.
- **No slot edit takes a snapshot.**
  - Add, Delete and Merge: `Sidebar::add_filament` and `Sidebar::delete_filament` (`GUI/Plater.cpp:5826-5895`), with
    `Plater::on_filament_count_change` and `Plater::on_filaments_delete` (`:21437-21500`).
  - The colour: `PlaterPresetComboBox::sync_colour_config` (`GUI/PresetComboBoxes.cpp:1629-1663`).
  - The flushing volumes dialog and its Re-calculate: `open_flushing_dialog` (`GUI/WipeTowerDialog.cpp:273-290`).
  - Add and Edit Mixed: `GUI/Plater.cpp:5042-5343`.
  - `get_next_color_for_filament` keeps its counter in a function-local `static` (`:8529-8531`), outside the stack.
- **A Delete or Merge rewrites the model's references without a snapshot.**
  - The volumes: `ModelVolume::update_extruder_count_when_delete_filament` (`:21480`).
  - The object, volume and support selectors: `update_objects_list_filament_column_when_delete_filament`.
  - Each plate's `filament_map`, `filament_nozzle_map`, `filament_volume_map` and first-layer sequence:
    `PartPlate::on_filament_deleted` (`GUI/PartPlate.cpp:5930-5952`).
  - An Add appends to the maps: `PartPlate::on_filament_added` (`:5901-5928`).

  An undo puts all of these back as they were saved, with no remap.

## Rust and web destinations

- **`PlaterSnapshot`** (`crates/ares-core/src/plater/snapshot.rs`).
  - It drops `slot_changes`, `slot_options` and `next_filament_colour`.
  - It keeps the model, `filament_edits`, `paint_edits`, the plate list, the arrange orders, the tower positions and
    the current plate.
  - It adds the model's slot remaps (below).
- **`ModelSnapshot`** (`crates/ares-core/src/project/domain/model_snapshot.rs`) takes the per-plate `PlateSettings`
  (`model_settings.plates`), the `PartPlate` records.
- **`SlotOptionsSnapshot`** (`project/domain/slot_options.rs`) is removed. Apart from the plates, it held
  `project_settings_raw` and `settings`, which are `project_config`.
- **`editFilamentSlots`** (`web/app/src/state/filamentAssignment.ts`) takes no snapshot for any kind.

### The split of `SlotOptionsSnapshot.plates`

| `PlateSettings` field | Written by a slot edit (`remap_plate_metadata`) | Upstream owner | Snapshot |
|---|---|---|---|
| `metadata` `filament_maps` / `filament_map`, `filament_nozzle_map`, `filament_volume_map` | Add and Delete/Merge | `PartPlate::m_config` (`PartPlate.cpp:5901-5952`) | kept |
| `metadata` `first_layer_print_sequence`, `other_layers_print_sequence` | Delete/Merge | `PartPlate::m_config` (`update_first_layer_print_sequence_when_delete_filament`) | kept |
| other `metadata` (name, lock, bed type, print sequence, ...) | no | `PartPlate` `m_name`, `m_locked`, `m_config` | kept |
| `model_instances` | no | `PartPlate` `obj_to_instance_set` (`PartPlate.hpp:750-761`) | kept |

Every field is `PartPlateList` state, so the plates move whole into the model's part of the snapshot. Nothing in them
is `project_config`.

### The model's slot remaps (an Ares compatibility shell)

- **Why slicing needs them.** Slicing and the layer-height session rebuild the project from the loaded bytes. They
  replay the session's edits on it (`project/domain/plater_edits.rs` `apply_plater_edits`).
- **What changes.**
  - The slot log stays the replay of `project_config` (`replay_slot_options`).
  - The references that Add, Delete and Merge rewrote in the model and the plates are model state. These are the
    assignments, the paint, the support selectors, the tool changes and the plate maps and orders.
  - Their changes become `PlaterSession.slot_remaps`. The snapshot holds it and `PlaterEdits.slot_remaps` carries
    it, and `apply_plater_edits` replays it in place of the log's `Slots` entries.
- **Without it,** an undo past a Merge would save the restored extruder but slice the remapped one.
- **Scope.** It is a temporary shell around `Model` state until slicing takes the session's model.

## Included behaviour

- Undo and redo restore the model, the selection, the plates, the arrange orders and the tower positions.
- The slots, their colours, flushing volumes and mixed recipes, the project config and the next Add colour stay as the
  last slot edit left them.
- No slot edit is an undo step. This covers Add, Delete, Merge, the colour, the flushing volumes dialog,
  Re-calculate, and Add and Edit Mixed.
- After an undo past a Delete or Merge, the model keeps the raw extruder ids it was saved with. Save Project and the
  slice both see them.

## Deferred

- **The clip after an undo past a Delete.** An extruder above the new slot count (`update_objects_list_filament_column`)
  is not measured: a cube on 3, Delete 3, Undo.
- **Preset changes and AMS sync.** Undo of these is not covered; they are not slot edits.
- **Existing defers.** The gizmo snapshots and the history list stay deferred (`web-plater-undo-redo.md`).

## Architecture decision: an undo step is the model and the plates

**Context.** User decisions of 2026-11-23 (`web-physical-filament-slots.md`) and 2026-12-02
(`web-slot-colour-picker.md`, `web-flushing-volumes-dialog.md`) put the slot edits and the slot options in the undo
snapshot. They gave Add, Delete, Merge, the colour and the flush dialog their own snapshots: "in Ares, undo never loses
a later slot edit". Add and Edit Mixed then took no snapshot, as upstream (`web-mixed-filament-edit.md`). So an undo
past one of them reverted the mixed edit. A colour edit or a Delete took its own undo step, so Undo reverted the slot
edit instead of the earlier model edit.

**Decision (user, 2026-12-12).** Port upstream. This supersedes the decisions of 2026-11-23 and 2026-12-02 on slot
undo.
- An undo snapshot is the model and the `PartPlateList`, with the selection (`UndoRedo.cpp:937-981`;
  `Plater.cpp:15269-15341`, `:15415-15554`).
- No slot edit is an undo step. This covers Add, Delete, Merge, the colour, flush, Re-calculate, and Add and Edit
  Mixed.

**Consequences.**
- Undo never reverts a slot edit.
- An undo past a Delete or Merge leaves model ids that are not remapped. Native does the same.

## Verification

**Native GUI witnesses.** These use the official 2.5.0 GUI on the X1C project `physical-control.3mf` with
`filament_colour` set to #0086D6 #F4EE2A #96A53B. Its cube is on extruder 1. Each witness ends with Save Project as.

| # | Steps | Native save |
|---|---|---|
| A | Add Mixed 1+2, cube -> 4, edit ratio to 75, Undo | cube 1; slot 4 ratios `0.7500,0.2500`, colour #219F72 |
| B | cube -> 2, slot 1 colour -> #C12E1F, Undo | cube 1; #C12E1F kept; flush `0,419,357,89,0,280,206,280,0` kept |
| C | cube -> 3, Delete slot 1, Undo | 2 slots #F4EE2A #96A53B; cube 1, not remapped |
| D | cube -> 2, Undo, slot 1 colour -> #C12E1F, Redo | cube 2; #C12E1F and the flush of B kept |
| E | cube -> 2, Merge slot 1 into 3, Undo | 2 slots #F4EE2A #96A53B; cube 1, not remapped to 2 |

On the current shell, the browser differs from these saves after Undo or Redo:

| # | Browser result |
|---|---|
| A | Loses the ratio edit: `0.5000,0.5000` in #59AA56. |
| B | Undoes the colour: #0086D6 with an all-280 flush matrix. The cube stays on 2. |
| C | Restores slot 1 and leaves the cube on 3. |
| D | Redo puts the colour back to #0086D6. |
| E | Restores slot 1. |

Before the Undo, the browser matches Native, including B's flush matrix.

**Browser E2E** (`web/e2e/undoSlotEdits.spec.ts`) runs witnesses A to E on that project.
- After each Undo or Redo, Save Project holds the Native save's cube extruder, slot colours, mixed ratios and flush
  matrix.
- E also slices. The G-code uses only filament 1, the one the saved cube names.
- Each test fails first on the current shell.

**The specs that asserted undoable slot edits flip to upstream**, in the tests commit:
- `slotColourPicker.spec.ts`: Undo keeps the gradient.
- `flushingVolumesDialog.spec.ts`: Undo and Redo keep the edit.
- `physicalFilamentSlots.spec.ts`: Undo after Remove last, Merge or Delete keeps the slots and the merged assignment.

The mixed add and edit specs already expect no undo step and stay as they are.
