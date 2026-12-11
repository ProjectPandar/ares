# Edit Mixed Filament

## Source boundary

OrcaSlicer 40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19. Paths are relative to `src/`.

- **The entries.** In the "Mixed Filament" panel (`slic3r/GUI/Plater.cpp:4454-4777`), each row opens
  `Sidebar::edit_mixed_filament` for its slot from three places:
  - its swatch (`:4549` for a gradient, `:4553` for a solid colour);
  - its components (`content_panel`, `:4721`), whose tooltip is "`a` (x%) + `b` (y%)" (`:4703-4711`);
  - its menu button (tooltip "Edit / Delete / Merge"), whose menu starts with "Edit" (`:4723-4735`).
- **`Sidebar::edit_mixed_filament`** (`:5188-5343`) reads the slot's stored keys:
  - `filament_mixed_components` is split on "," with `%u`.
  - `filament_mixed_sublayer_ratios` is split with `%f`. Each ratio becomes `(int)(v * 100 + 0.5f)`, the rule the
    row's percentages already use (`:4473-4481`).
  - Fewer than two components start the dialog at 1 + 2, 50/50. A ratio count that differs from the component count
    is reset to an even split (`:5228-5238`).
  - It reads the gradient keys (`:5240-5261`).
- **The dialog.** It opens `MixedFilamentDialog`'s edit constructor (`MixedFilamentDialog.cpp:170-193`), titled
  "Edit Mixed Filament", with `m_result` set to the stored slot. Its rows, ratio editor and 10..90 clamp are the add
  dialog's.
  - The clamp runs only when a ratio is typed (`commit_ratio_editor`, `:575-605`). An OK without typing returns the
    stored percentages as they are.
- **On OK** the edit writes in place, at the same slot index (`:5265-5336`):
  - **`filament_mixed_components`**: the ids joined with ",".
  - **`filament_mixed_sublayer_ratios`**: `%.4f` of `ratio / sum` over the dialog's percentages. A sum of 0 or less
    counts as 100. This is `format_mixed_ratios` (`libslic3r/FilamentMixer.cpp:444-459`).
  - **The four gradient keys.** A missing key is first created holding one default, then grown with defaults up to
    the slot. A result without a gradient stores false, "", "" (`serialize_mixed_gradient_curve_if_custom`,
    `:5014-5017`) and false.
  - **`filament_colour` and `filament_multi_colour`.** Where the slot exists, they are `blend_mixed_color` of the
    components and percentages over the current physical colours (`:4324-4333`, `Slic3r::blend_color_multi`).
- **What the edit leaves.** It writes no `filament_colour_type`, preset, per-filament value, flush key,
  `filament_is_mixed`, other slot, or model assignment.
  - The slot keeps its preset even when its first component changes. Add takes `components[0]`'s preset
    (`:5126-5127`).
- **Afterwards** it runs `update_mixed_filament_list`, `update_dynamic_filament_list`, the dirty flag and a background
  reslice (`:5339-5342`).
- **No undo step.** Neither `Sidebar::add_mixed_filament` with `create_mixed_filament_from_result` (`:5042-5186`) nor
  `edit_mixed_filament` (`:5188-5343`) calls `take_snapshot`, so neither is an entry on the undo stack
  (`UndoRedo::StackImpl::take_snapshot`, `slic3r/Utils/UndoRedo.cpp:937`).

## Current Ares shell

- **Slicing.** The core already slices an edited slot. Ares CLI matches Native in both lanes on Native GUI saves
  before and after an edit of the ratio, and of the components.
- **The edits.** `FilamentSlotEdit` (`plater/physical_slots.rs`) has no in-place edit of a mixed slot.
- **The panel.** The web's "Mixed Filament" rows (`MixedFilaments.tsx`) are read-only.
- **Undo.** The web takes an undo snapshot before every slot edit (`state/filamentAssignment.ts` `editFilamentSlots`),
  so Undo removes an added mixed slot.

## Included behaviour

1. **The edit.** `FilamentSlotEdit::EditMixed { slot, components, ratios }` edits a mixed slot that has two
   components and no gradient. The components are two distinct physical slots, and the percentages are whole numbers
   of 0 or more.
   - It writes the keys above.
   - Its colour is `blend_color_multi` of the components' current colours.
   - It is recorded as one slot edit, so the slice replay, Save and the session's saved state carry it like the other
     slot edits.
2. **The row.** The swatch and the components are buttons that open the dialog. The components keep their visible
   text and take the upstream tooltip. A menu button "Edit / Delete / Merge" opens a menu with "Edit".
3. **The dialog.** The add dialog is titled "Edit Mixed Filament" when it edits. It opens on the row's components and
   percentages. A typed ratio clamps as in add, and an OK without typing keeps the stored percentages. Cancel and
   Escape write nothing.
4. **No undo step.** The web takes no undo snapshot before an add or an edit of a mixed filament. Undo then goes back
   past it, to the edit before.
5. **Package.** `editFilamentSlots({ kind: "edit_mixed", slot, components, ratios })`.

## Deferred

- **Merge with, Delete, and the title row's remove-last and delete-all.** These are `change_filament`,
  `delete_filament` and `remove_all_mixed_filaments` (`:5345-5378`, `:5839-5895`). They remap the model's assignments
  and paint.
- **Gradient slots, and slots without exactly two components.** Their rows open no dialog until the gradient and
  three-component dialog slices. The upstream dialog shows its gradient and triangle controls for them, and starts a
  slot with fewer than two components at 1 + 2.
- **The row menu's icon.** The web shows "⋯" with the upstream tooltip in place of `menu_filament.svg`.
- **The list refresh's recolour of every mixed slot** (`update_mixed_filament_list`, `:4495-4506`), as in the add
  spec. The edited slot gets its own blend above.
- **The dialog's extras.** The recommendations, the preview and the type-mismatch gate, as in the add spec.
- **What an undo snapshot holds.** The web's snapshot restores the slot edits and slot options with the model
  (`plater/snapshot.rs`). Native's holds only the model and plates (`UndoRedo.cpp:937-975`). Undoing an entry made
  before an add or an edit therefore still restores the slots as they were then. This holds for every slot edit and
  is left for its own slice.

## Verification

**Native GUI witnesses** (official 2.5.0, a row edit, then OK and Save):

| Project | Edit | Keys that change |
|---|---|---|
| X1C, #F2754E #00FF00 #96A53B, mixed 4 = 1+2 50/50 #80BB22, cube on 4 | ratio 25 | ratios `0.2500,0.7500`; colour and multi `#41E011` |
| the same with slot 3 on Bambu PLA Matte, cube on 1 | 2 + 3, ratio 25 | components `2,3`; ratios `0.2500,0.7500`; colour and multi `#70BE2B`; slot 4 stays Bambu PLA Basic |

Native slices both saves in both lanes. The ratio edit changes the cube's tool changes from 24/28 to 13/15 per tool.

**Public-API browser E2E** (`web/e2e/mixedFilamentEdit.spec.ts`) on `tests/parity/mixed-filament-runtime/physical-control.3mf`:

- **Ratio.** Add 1 + 2 and put the cube on 4. A click on the row's components opens "Edit Mixed Filament" at
  "1 50% + 2 50%". Ratio 25 and OK give the row "1 25% + 2 75%" in #41E011.
  - Save holds the ratios, colours, components and gradient keys above. The preset, colour type and flush keys are
    unchanged.
  - The browser G-code equals Native on the saved project, in the official and the seeded lane.
- **Components.** With slot 3 on Bambu PLA Matte, the row menu's Edit, filaments 2 and 3, and ratio 25 give
  "2 25% + 3 75%" in #70BE2B. Save keeps slot 4's Bambu PLA Basic preset and per-filament values and the flush
  matrix.
- **Table and undo.** On the recipe table's colours, an edit to 3 + 1 gives the measured #59AA56. A further edit to
  ratio 33 gives the interpolated #74B345.
  - Undo after an add or an edit leaves the slot.
  - Cancel and Escape leave it.
  - The dialog reopens on the stored values.

The add spec's table test now checks that Undo leaves an added slot.

Each new test fails on the current shell: the edit tests fail at the missing row button and the add test at Undo.
