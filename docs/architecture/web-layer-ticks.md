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
  - Load is the reader of `bbs_3mf.cpp:3414-3498`, which keeps the file's order.

## Current Ares shell

- **The slider** (`web/app/src/preview/LayerSlider.tsx`) has two thumbs and the selected-thumb state
  (`selection`, `state/store.ts:55`, IMSlider `m_selection`). It draws no ticks and has no menu or delete icon. Its
  layer Zs are the viewer's `Float32Array` (`crates/ares-wasm/src/moves.rs:97`).
- **The core** loads a project's ticks (`project/plate_custom_gcodes.rs`) and keeps them by plate index across plater
  edits and in its snapshots (`project/domain/model_snapshot.rs`). The plater slice passes each plate's ticks
  (`crates/ares-wasm/src/plater.rs:350-361`).
- **Nothing edits a plate's ticks.**
- **Save refuses any project with ticks** (`project/export/scene.rs:41`, "custom layer G-code").

## Included behaviour

1. **Tick markers.** The slider shows a grey marker for the current plate's ticks, as in `draw_ticks`
   (`IMSlider.cpp:728-827`), in layer order.
   - A tick goes to the first layer whose Z is at least its print Z less 0.0011 (`get_tick_from_value`,
     `:1795-1805`, `epsilon()` `IMSlider.hpp:31`).
   - A layer keeps the first tick, in the file's order, that lands on it (`SetTicksValues`, `IMSlider.cpp:284-288`).
   - A tick above the top layer has no marker (`check_layers_slider_values`, `GUI_Preview.cpp:460-475`).
   - Each marker carries its type's label: "Color" for ColorChange and ToolChange, then "Pause", "Template", "Custom"
     (`draw_custom_label_block`, `IMSlider.cpp:691-726`). Its accessible name is the label and the layer, for example
     "Color at layer 23".
   - Ticks loaded from a project show the same way.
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

   The refusal at `scene.rs:41` goes. A project without any plate entry writes no file, as today.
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

Public-API browser E2E (`web/e2e/layerTicks.spec.ts`), with the project generator `web/e2e/layerTicksProject.ts`.

**The project** is generated from `tests/parity/type2-tower-entry-z/j1-two-tools.3mf` (Snapmaker J1, two PLA: red
filament 1, blue filament 2; coral.stl prints with filament 1, azure.stl with filament 2). azure.stl is moved to a
second plate and set to filament 1. So each plate prints with filament 1 alone, the colour can change on both, and
the mode is MultiAsSingle. The J1 slices on the current shell (`changeFilament.spec.ts`,
`physicalFilamentSlots.spec.ts`), so this slice does not depend on the Bambu layer change fix.

Tests:
- **Add.**
  1. Slice all, put plate 1's top thumb ten layers below the top, and add Change Filament → Filament 2.
  2. Only plate 1's slice drops.
  3. After plate 1 slices again, a "Color" marker shows at that layer. Filament 2 (T1) is first selected inside that
     layer.
  4. Save writes exactly plate 1's entry with one `layer`: `top_z` (the slider's float Z, 17 significant digits),
     `type="2"`, `extruder="2"`, filament 2's colour, `extra=""`, `gcode="tool_change"`, and mode MultiAsSingle. No
     entry for plate 2.
  5. Native: plate 1's G-code, and the re-saved ticks file.
- **Saved tick and Delete Filament Change.**
  1. The project saved with the tick shows its marker once it is opened again and sliced.
  2. On that layer the menu has "Delete Filament Change" and no "Change Filament". The deletion drops plate 1's slice.
  3. After the slice, no marker shows and filament 2 is never selected.
  4. Save writes plate 1's entry with no `layer`.
  5. Native again.
- **The delete icon.** The icon shows only while the selected thumb is on the tick. A click deletes the tick, drops
  plate 1's slice, and Save writes the entry with no `layer`.
- **Disabled.** On the source project (both filaments on one plate), "Change Filament" is disabled, and Escape
  closes the menu.
- **Loaded ticks.** `tests/parity/custom-gcode-overview/two-plates.3mf` (Ender-3, one filament, 0.2 mm layers) has
  one tick of each type, in no order, on plate 1. Its markers are, in order: Template at layer 1, Color at 2, Color
  at 5, Pause at 6, Pause at 8, Custom at 50. Ticks at 0.2 and 0.1995 fall on layer 1 after the Template. The tick
  at 1000 is above the top layer.

**Native.** The runner test `runner::web_layer_ticks` runs through the parity oracle env, in the official and the
seeded lane.
- It compares plate 1's browser G-code with Native `--slice 0` on the saved bytes.
- It has Native re-save the project (`--export-3mf`) and compares the two `custom_gcode_per_layer.xml` byte for
  byte.

Before any fix, the same runner test is checked with the Ares CLI's G-code on a project carrying the same tick. That
way a core gap shows before the slice depends on it.

Each new test fails on the current shell: the thumb's right click opens no menu, or no marker is shown.
