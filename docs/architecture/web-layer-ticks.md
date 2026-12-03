# Filament change ticks on the layer slider

## Source boundary

OrcaSlicer 40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19. Paths are relative to `src/`.

- **The menu.** A right click on the selected thumb of the Preview's layer slider opens a menu
  (`slic3r/GUI/IMSlider.cpp:1155-1158`, one-layer mode `:1222-1225`, `render_menu` `:1494-1519`). The tick is placed at
  the selected thumb's layer (`add_code_as_tick`, `:424-449`).
  - **No tick at that layer: the add menu** (`render_add_menu`, `:1521-1576`). With more than one filament it has
    "Change Filament", a sub-menu with "Filament N" for each filament, shown with the filament's colour (`:1556-1568`).
    The sub-menu is disabled when the colour can't change (`m_can_change_color`). That is the case when:
    - the current plate prints with more than one filament (support excluded,
      `Preview::update_layers_slider_mode`, `GUI_Preview.cpp:499-543`);
    - or spiral vase is on (`IMSlider::SetModeAndOnlyExtruder`, `IMSlider.cpp:365-384`);
    - or the print is by object (`SetDrawMode`, `:358-363`).
  - **A ToolChange tick at that layer: the edit menu** (`render_edit_menu`, `:1578-1634`). It has "Change Filament" →
    "Filament N", which switches the tick's filament (`switch_code_for_tick`, `TickCode.cpp:176-190`), and
    "Delete Filament Change" (`:1621-1626`).
  - **The delete icon.** When the selected thumb is on a tick, a delete icon is drawn next to it. A click deletes the
    tick (`IMSlider.cpp:808-825`, `delete_tick` `:451-455`).
- **The tick.** `TickCodeInfo::add_tick` (`TickCode.cpp:102-127`) stores the tick's type, filament and colour.
  - The print Z is the slider's value at that layer: the G-code viewer's layer Z, a float widened to double
    (`GetTicksValues`, `IMSlider.cpp:255-270`).
  - A ToolChange's colour is the target filament's colour (`get_color_for_tick`, `TickCode.cpp:81`). Its extra is
    empty.
  - The ticks' mode is the slider's mode (`m_force_mode_apply`, `IMSlider.cpp:267`). It is MultiAsSingle with more
    than one filament and a plate that prints. It is SingleExtruder otherwise (`SetModeAndOnlyExtruder`, `:367`).
- **Commit** (`slic3r/GUI/Plater.cpp:8195-8215`).
  - The whole slider tick set replaces the current plate's entry: `plates_custom_gcodes[curr_plate_index]`.
  - A ToolChange, Custom, Template or PausePrint change marks the current plate's slice invalid.
  - The project becomes dirty. No undo snapshot is taken. Deleting a tick commits the same way, with the deleted
    tick's type.
- **Slicing** reads the plate's ticks (`libslic3r/Print.cpp:790-791`). A ToolChange tick changes the filament at its
  layer (`ToolOrdering::assign_custom_gcodes`).
- **Save** (`libslic3r/Format/bbs_3mf.cpp:9079-9132`, called at `:6747-6749`) writes
  `Metadata/custom_gcode_per_layer.xml` (`:244`) when `plates_custom_gcodes` has any entry, even an empty one.
  - The root is `custom_gcodes_per_layer`. Each entry is a `plate` with:
    - `plate_info id` = index + 1;
    - a `layer` per tick, with the attributes `top_z`, `type` (the number), `extruder`, `color`, `extra`, `gcode`. The
      `gcode` is "tool_change" for ToolChange, `machine_pause_gcode` for PausePrint, `template_custom_gcode` for
      Template, else the extra;
    - `mode value`: SingleExtruder, MultiAsSingle, or MultiExtruder for anything else.
  - The tree is written by `boost::property_tree::write_xml`. A double is written with 17 significant digits
    (`stream_translator`, `max_digits10`). Then every `><` becomes `>\n<`.
  - Load is the reader of `bbs_3mf.cpp:3208-3292`.

## Current Ares shell

- **The slider** (`web/app/src/preview/LayerSlider.tsx`) has two thumbs and the selected-thumb state
  (`selection`, `state/store.ts:54`, IMSlider `m_selection`). It draws no ticks and has no menu or delete icon. Its
  layer Zs are the viewer's `Float32Array` (`crates/ares-wasm/src/moves.rs:88`).
- **The core** loads a project's ticks (`project/plate_custom_gcodes.rs`) and keeps them by plate index across plater
  edits and in its snapshots (`project/domain/model_snapshot.rs`). The plater slice passes each plate's ticks
  (`crates/ares-wasm/src/plater.rs:329-340`).
- **Nothing edits a plate's ticks.**
- **Save refuses any project with ticks** (`project/export/scene.rs:37`, "custom layer G-code").

## Included behaviour

1. **Tick markers.** The slider shows a grey marker at each of the current plate's ticks, at the layer whose Z is the
   tick's print Z, as in `draw_ticks` (`IMSlider.cpp:728-827`). Each marker carries its type's label: "Color" for
   ColorChange and ToolChange, then "Pause", "Template", "Custom" (`draw_custom_label_block`, `:691-726`). Its
   accessible name is the label and the layer, for example "Color at layer 23". Ticks loaded from a project show the
   same way.
2. **The menu.** A right click (or the context-menu key) on the selected thumb opens the menu for that thumb's layer.
   - **No tick there.** The menu has "Change Filament" → "Filament N" for each filament, with its colour. Its disabled
     cases are those listed in the source boundary. With one filament there is no menu.
   - **A ToolChange tick there.** The menu has "Delete Filament Change".
   - Escape or a click outside closes the menu.
3. **The delete icon.** When the selected thumb is on a tick, a "Delete tick" button is shown next to it, and a click
   deletes the tick.
4. **The tick.** "Filament N" adds a ToolChange tick at the layer's Z, with filament N, filament N's colour, an empty
   extra, and the plate's mode as above.
5. **Commit.** Adding or deleting a tick replaces the current plate's entry through one plater-session edit.
   - Only that plate's slice result is dropped.
   - The project is marked changed.
   - The edit takes no snapshot of its own. The ticks are in the session's snapshots, as today.
6. **Slicing** the plate again uses the plate's new ticks.
7. **Save** writes `Metadata/custom_gcode_per_layer.xml` as `bbs_3mf.cpp:9079-9132`, byte for byte:
   - every plate entry, including an entry left with no tick;
   - the `type` number, the `gcode` attribute, the mode name and the `>\n<` layout;
   - `top_z` with 17 significant digits, as `%.17g`.

   The refusal at `scene.rs:37` goes. A project without any plate entry writes no file, as today.
8. **Package.** The plater session reads a plate's ticks and replaces them. A change frees that plate's viewer only.

## Deferred

- **The rest of the add menu**, each a later slice: Add Pause, Add Custom G-code (and its text window), Add Custom
  Template, and Jump to layer (`IMSlider.cpp:1530-1554`).
- **The rest of the edit menu**: switching a ToolChange tick to another filament (the edit menu's "Change Filament"),
  and the Pause, Custom G-code and Template rows (`:1587-1606`).
- **The coloured band** along the groove per filament range (`draw_colored_band`, `:619-689`), the hover tick
  (`draw_tick_on_mouse_position`, `:891`), the pause and custom icons, and the tick tooltip
  (`show_tooltip`, `:842-872`).
- **The automatic clean-up** of loaded ticks: `SetTicksValues` removes ToolChange ticks when the colour can't change,
  and every tick for a by-object print (`IMSlider.cpp:272-325`).
- **ColorChange ticks.** This build adds none from the slider.

## Verification

Public-API browser E2E (`web/e2e/layerTicks.spec.ts`).

**The project** is generated from `tests/parity/type2-tower-entry-z/j1-two-tools.3mf` (Snapmaker J1, two PLA, red
filament 1, blue filament 2). Object 2 is moved to a second plate and set to filament 1. So each plate prints with
filament 1 alone, the colour can change on both, and the mode is MultiAsSingle. The J1 slices on the current shell
(`changeFilament.spec.ts`, `physicalFilamentSlots.spec.ts`), so this slice does not depend on the Bambu layer change
fix.

Tests:
- **Add.**
  1. Slice all, move plate 1's top thumb to a middle layer, and add Change Filament → Filament 2.
  2. A "Color" marker shows at that layer.
  3. Only plate 1's slice drops.
  4. After plate 1 slices again, its G-code changes to filament 2 at that layer's Z.
  5. Save holds plate 1's entry with one `layer`: that `top_z`, `type="2"`, `extruder="2"`, filament 2's colour,
     `gcode="tool_change"`, and mode MultiAsSingle. It holds no entry for plate 2.
  6. Plate 1's browser G-code equals Native OrcaSlicer on the saved bytes.
- **Menu states.** With plate 1 set to print with both filaments, "Change Filament" is disabled. With one filament,
  the right click opens no menu.
- **Delete.**
  1. Delete the tick with "Delete Filament Change". Plate 1's slice drops again.
  2. Save holds plate 1's entry with no `layer`.
  3. The G-code equals Native again.
  4. Deleting with the delete icon does the same.
- **Loaded ticks.** A project saved with a tick shows its marker after it is opened again.

**Native.** The comparison runs through the parity oracle env, in the official and the seeded lane, with a runner
test of its own (`runner::web_layer_ticks`). It also has Native re-save the browser's project (`--export-3mf`) and
compares the two `custom_gcode_per_layer.xml` byte for byte. The Native witness, a ToolChange tick that changes the
filament on that layer, is checked with the Ares CLI on a hand-written project at the tests-only step, before any
fix. That way a core gap shows before the slice depends on it.

Each new test fails on the current shell because right-clicking the thumb opens no menu, or because no marker is
shown.
