# A plate's filament sequence

## Source boundary

OrcaSlicer 40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19. Paths are relative to `src/`.

- **The plate icon.** Each plate in the Prepare view draws a plate settings icon with the tooltip "Customize current
  plate" (`slic3r/GUI/PartPlate.cpp:2736-2749`). A left click makes the plate current and posts
  `EVT_OPEN_PLATESETTINGSDIALOG` (action 5, `slic3r/GUI/Plater.cpp:23482-23495`).
- **The dialog** is `PlateSettingsDialog`, titled "Plate Settings" (`Plater.cpp:23189-23191`). Its rows are plate name,
  bed type, print sequence, spiral vase, and the two filament sequence rows (`slic3r/GUI/PlateSettingsDialog.cpp:400-500`).
  The plate tab opens a variant with the two sequence rows alone, "only_layer_sequence" (`Tab.cpp:4211-4250`).
- **A sequence row** is a choice of "Auto" or "Customize". A drag list shows the order when the choice is Customize.
  - The list holds a swatch per filament of the project, with its colour and number
    (`DragCanvas::set_shape_list`, `DragCanvas.cpp:59-67`) over the project colours the dialog reads
    (`Plater::get_extruder_colors_from_plater_config`, `PlateSettingsDialog.cpp:322`, `:485`, `:602`).
  - The order is read left to right (`DragCanvas::get_ordered_shape_list`, `:109-122`).
- **"First layer filament sequence"** (`PlateSettingsDialog.cpp:466-494`).
  - It opens on Customize with the plate's own order when the plate has one, else on Auto with 1..N
    (`Plater.cpp:23202-23206`, `sync_first_layer_print_seq` `:598-612`).
- **"Other layer filament sequence"** (`OtherLayersSeqPanel`, `:201-390`).
  - Customize shows an add and a delete button and the list of layer ranges.
  - Each range reads "Layer", a begin input, "to", an end input, then its drag list (`append_layer`, `:302-347`).
  - **Layer inputs** (`LayerNumberTextInput`, `:54-200`). Each input chooses "End" or "Customize"; Customize takes a
    number. End is `MAX_LAYER_VALUE`, `INT_MAX - 1` (`:32-33`).
    - A typed number is clamped to 2..`MAX_LAYER_VALUE`. An empty input is invalid.
    - A begin above a valid end moves the end to the begin. An end below the begin keeps its previous value, or
      takes the begin when it had none (`validate_input_value`, `:80-118`).
    - Choosing Customize empties the number.
  - **New ranges.** The first range is 2 to End. An added range has an empty begin, End, and the order 1..N. Delete
    removes the last range and keeps at least one (`popup_layer`, `:349-358`).
  - **Order of ranges.** A committed layer number re-sorts the ranges: by begin, then by end, with invalid numbers
    last (`LayerSeqInfo::operator<`, `:38-52`; `EVT_NEED_RESORT_LAYERS`, `:270-282`).
  - It opens on Customize with the plate's ranges when the plate has them, else on Auto
    (`Plater.cpp:23208-23213`). The flat form is `begin end f1..fN` per range (`ParameterUtils.cpp:11-49`).
- **Mixed filaments.** When any filament is mixed, both choices are disabled and the dialog shows "The filament list
  contains mixed filaments. Custom filament sequence will not take effect." (`PlateSettingsDialog.cpp:502-518`).
- **OK / Cancel.**
  - OK first checks the ranges. A range with an invalid number shows "Please input layer value (>= 2)." and the
    dialog stays open: the range check is at `:283-300` and OK returns early on its "Invalid" reply at
    `:529-539`.
  - Then `Plater.cpp:23229-23236` applies each row: Customize stores the order (`set_first_layer_print_sequence`,
    `set_other_layers_print_sequence`), Auto erases the plate's keys (`PartPlate.cpp:5641-5682`).
  - The handler takes no undo snapshot. It marks the project dirty and updates the plater. The plate's config is part
    of every snapshot (`PartPlate.hpp:736-759`).
- **Slicing.** A change of `first_layer_print_sequence`, `other_layers_print_sequence` or
  `other_layers_print_sequence_nums` invalidates the wipe tower and skirt steps (`libslic3r/Print.cpp:551-553`,
  `:603-604`), so the plate slices again. The plate's keys apply over the project config.
- **Save** writes the plate's three keys when present (`bbs_3mf.cpp:8456-8482`); load reads them (`:4655-4661`).

## Current Ares shell

- **Plate rows.** The plate rows (`web/app/src/sidebar/ObjectList.tsx:180-235`) carry Arrange, Lock, the dual-nozzle
  Filament grouping icon, and Delete. There is no plate settings icon.
- **The core** already slices a plate's own sequence.
  - `project/plate_config.rs:89-160` applies the plate keys over the project.
  - The tool ordering reads them (`project_slice/gcode_emit/tool_ordering/first_layer.rs:192`, `reorder.rs:92`).
  - Save keeps a plate's source keys (`project/export/scene.rs:309-320`).
- **The session plate** (`plater/plate_list.rs`) holds the plate's edited grouping
  (`plater/plate_grouping.rs`). The slice replay and Save write it into that plate's metadata
  (`project/domain/plater_edits.rs`, `project/export/scene.rs`). Nothing can change a plate's sequence.
- **Filament colours and mixed slots** are in the web's filament slot view (`FilamentSection.tsx`, `isMixed`).

## Included behaviour

1. **The icon.** Each plate row shows a "Customize current plate" icon. A click makes the plate current and opens the
   dialog for that plate. It is disabled while slicing or arranging, like the other plate icons.
2. **The dialog** "Plate Settings" holds the two sequence rows of `PlateSettingsDialog`, with OK and Cancel. Escape
   cancels.
   - **The rows** open as `Plater.cpp:23202-23213`: Customize with the plate's own order, else Auto.
   - **Swatches** show each project filament's colour and number, in order. Drag moves a swatch. Each swatch also has
     "Move filament N earlier" and "Move filament N later" buttons.
   - **Other layers** follow `OtherLayersSeqPanel`: the add and delete buttons, each range's "Layer" begin "to" end
     inputs with End or Customize, the clamp, the begin/end rules, and the re-sort on a committed number.
   - **Mixed filaments** disable both choices and show the warning.
3. **OK.**
   - A range with an invalid number shows "Please input layer value (>= 2)." and keeps the dialog open.
   - Otherwise each row is applied through one plater-session plate edit. Customize stores the order, and End is
     stored as `MAX_LAYER_VALUE`. Auto clears the plate's keys.
4. **Invalidation.** When the plate's sequences changed, only that plate's slice result is dropped. Cancel, or OK with
   nothing changed, changes nothing.
5. **The slice and Save.**
   - The sequences live on the session plate. The slice replay writes them into that plate's metadata, replacing the
     source plate's keys, so the slice applies them over the project.
   - Save writes `first_layer_print_sequence`, `other_layers_print_sequence` and `other_layers_print_sequence_nums`
     for a Customize row, and none of a row's keys for Auto.
   - A plate whose sequences were never edited keeps its source keys, as today.
6. **Undo.** The edit takes no snapshot of its own. The plate's sequences are part of the session's snapshots.
7. **Package.** The plater session reads a plate's sequences and sets them. A change frees that plate's viewer only.

## Deferred

- **The dialog's other rows**, each a follow-up slice in the same dialog:
  - plate name ("Edit current plate name"), which the web neither shows nor edits;
  - plate bed type ("Same as Global Plate Type");
  - plate print sequence ("Same as Global Print Sequence");
  - spiral vase ("Same as Global" / Enable / Disable).
  Each needs its plate override in the session and the slice. Until then the dialog has no control for them.
- **The icon's changed texture** when the plate holds settings (`has_plate_settings`, `PartPlate.cpp:2737-2749`). It
  counts every row, so it lands with the last of them.
- **The plate tab's** `first_layer_sequence_choice` / `other_layers_sequence_choice` route (`Tab.cpp:4211-4250`): the
  web has no plate tab.
- **A filament count change.** Adding a filament appends it to each stored order, and deleting one removes and
  renumbers it (`PartPlate::update_first_layer_print_sequence`, `:5683-5724`, and `..._when_delete_filament`,
  `:5726-5752`, from `Plater.cpp:21448-21468`). The web's filament add and delete leave the plate's sequences as they
  are until that slice.
- **A GUI project-load witness.** No oracle here loads a project through the GUI, so the gate above is read from
  the source. Upstream's own dirty check compares thumbnail lists parsed rather than as text (`Preset.cpp:4127`,
  `:4159-4165`), so the spelling the machine slot pins is not a change a GUI save would record by itself: the entry
  pins that slot's gate, nothing more. A patched project-load probe would settle both.

## Verification

Public-API browser E2E (`web/e2e/plateFilamentSequence.spec.ts`).

**The project** is `tests/parity/filament-group-flush-mechanisms/x2d_pla_other_layers_ascending_custom_order.3mf`
(X2D, three PLA, one object per filament), with:
- a copy of the filament 1 object on a second plate;
- the project-level sequence keys at their defaults.

So plate 1 holds the file's own sequence (first layer 1 2 3, layers 2 to 6 in 1 2 3) and plate 2 none.

**The project's recorded changes.** The saved project lists one key per preset slot in
`different_settings_to_system`: the skip points on the process slot, and the printer note on the machine slot, each
at the value the project carries. The printer note is a machine setting that renders nothing and only echoes into
the G-code's config block (`Preset.cpp:1627`), so it makes the machine slot's entry non-empty without changing a
slice. That entry is what keeps upstream's two project-load gates in agreement. A GUI project load refreshes the
keys a slot does not list from that slot's system preset, and only when that slot's own entry is non-empty
(`Preset::load_external_config`, `Preset.cpp:1090-1118`, refreshing at `:1107-1114` over
`PresetBundle::project_different_keys`, reached per slot from `PresetBundle.cpp:6314-6328`). The command line
instead refreshes every unlisted key of both the process and the machine as soon as any slot's entry is non-empty
(`OrcaSlicer.cpp:2775-2779`, applied in the write-back at `:3190`). With a non-empty machine entry the two
readings coincide: every printer key the slot does not list, `thumbnails` among them (`Preset.cpp:1626`), comes
from the machine's system preset, so the comparison asserts the same bytes either way.

Tests:
- **Opening.** Plate 1's icon opens "Plate Settings" with both rows on Customize and the file's orders. Plate 2's opens
  on Auto.
- **Customize.**
  1. Move filament 3 to the front of plate 1's first layer and OK.
  2. Only plate 1's slice drops.
  3. Save holds `first_layer_print_sequence` "3 1 2" and the range on plate 1 only.
  4. Plate 1's browser G-code equals Native OrcaSlicer on the saved bytes.
- **Auto.** Both rows of plate 1 set to Auto: Save holds no sequence on plate 1, and the G-code equals Native again.
- **Ranges.**
  - An added range with an empty begin keeps the dialog open with "Please input layer value (>= 2).".
  - A begin of 1 becomes 2, and the range 2 to 4 sorts before 2 to 6.
  - Save holds both ranges, sorted.
- **Mixed filaments.** With filament 3 mixed, both choices are disabled and the warning shows.
- **Undo.** Undo after the edit and a later lock restores the state each snapshot holds.

**Native.** The comparison runs through the parity oracle env, in the official and the seeded lane. The Native witness
on this project: a plate-only first layer "3 1 2" prints filament 3 first on layer 1. A range of 3 2 1 reorders layers
2 to 6. Auto follows the flush-driven order. Each differs from the file's order.

Each new test fails on the current shell at the missing "Customize current plate" icon.
