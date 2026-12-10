# Web plater: Color Painting used filaments and "Remap filaments"

## Problem

The Prepare toolbar shows Color Painting from two filaments (`web/app/src/viewport/PlaterToolbar.tsx`), but the
button opens nothing. A painted 3MF opens with no way to see which filaments its paint uses, or to move a painted
colour to another filament. In OrcaSlicer the gizmo lists the selected object's used filaments under "Remap
filaments" and moves every painted facet and base extruder of one filament to another with one Remap.

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/slic3r/GUI/Gizmos/GLGizmoMmuSegmentation.cpp`:

- **Selectable and activable.** `on_is_selectable` (`:84-88`): an FFF printer and more than one filament.
  `on_is_activable` (`:90-95`): a non-empty selection that is a single full instance or volumes.
- **Remap table.** `init_extruders_data` (`:110-123`) resets `m_extruder_remap` to the identity, one entry per
  filament.
- **Used filaments.** `update_used_filaments` (`:978-1004`), refreshed on open (`update_from_model_object`,
  `:778-792`), after a model update (`update_model_object`, `:699-722`) and after a remap (`:1181`):
  - each model part's base filament, `ModelVolume::extruder_id()` (`Model.cpp:2690-2701`: the part's own non-zero
    `extruder`, else the object's, else 1), with 0 read as filament 1;
  - every state `TriangleSelector::extract_used_facet_states` finds in the part's painting, `Extruder1` being
    filament 1;
  - only filaments below the filament count; the set is ordered.
- **Remap row.** `render_filament_remap_ui` (`:1006-1096`) shows one swatch per used filament. A click opens a "To:"
  popup listing every filament, and a pick sets that filament's target and closes the popup. A swatch whose target
  differs carries a bubble of the target's colour and the tooltip "`n` >> `m`".
- **Buttons.** In the "Remap filaments" tree node (`:470-500`), Remap is disabled while the table is the identity.
  Reset shows only when some entry differs. Either button resets the table to the identity, Remap after applying it.
- **Apply.** `remap_filament_assignments` (`:1097-1184`):
  - an identity table returns before any snapshot;
  - otherwise it takes one snapshot, "Remap filament assignments" (`GizmoAction`);
  - for each model part in order it calls `remap_triangle_state` with filament `i` mapped to its target;
  - it reads the part's current `extruder_id()`. If that filament's target differs, it writes the target to the
    part's own `extruder` when that is set and non-zero, else to the object's (`:1141-1156`). The object write is
    seen by the next part that reads the object's filament, so a part after it maps the already-mapped value;
  - `update_model_object` stores each part's `mmu_segmentation_facets`, which the 3MF writer (`bbs_3mf.cpp`
    `paint_color`) and the slice read.
- `libslic3r/TriangleSelector.cpp`: `remap_triangle_state` re-serializes the tree. States 3 and above use the
  extended nibble encoding (`:1855-1870`), so a remap of state 2 to 3 changes the code's length.

## Destination

- **Core**, new `crates/ares-core/src/project/domain/filament_remap.rs`:
  - `ProjectObject::used_filaments(count)` ports `update_used_filaments` over the existing
    `FacetsAnnotation::used_states` and `ProjectVolume::effective_filament`.
  - `PlaterSession::remap_filaments(object, targets)` ports `remap_filament_assignments` for one object by its id.
    `targets[i]` is filament `i + 1`'s target, one entry per filament; an identity table changes nothing. The
    painting goes through the existing `FacetsAnnotation::remap_states`, and the base write sets the part's or the
    object's `extruder` exactly as `:1141-1156`. It does not use `set_filament`, which also clears part overrides.
  - The session records the edit so every reload of the source project replays it, as it does the filament edits:
    - the extruder writes go into `filament_edits`;
    - each remapped part's painting goes into a new `paint_edits` map, keyed by object and part id;
    - `PlaterEdits` carries `paint_edits`, and `apply_plater_edits` sets them after the slot changes;
    - a later filament slot insert or delete remaps the stored painting, as it remaps `filament_edits`;
    - `PlaterSnapshot` holds `paint_edits`, so undo restores them with the model.
  - The project save writes each triangle's `paint_color`, as `bbs_3mf.cpp:7748-7787` does through
    `FacetsAnnotation::get_triangle_as_string` (`Model.cpp:4112-4134`), ported as `triangle_as_string`. Until now the
    save refused any painted part.
- **WASM**, `crates/ares-wasm/src/plater/`: `remapFilaments(object, targets)` returning the layout, and the
  `usedFilaments` of each object in the scene and layout objects.
- **Package**, `web/packages/ares-wasm-js`: the `remapFilaments` edit and the `usedFilaments` field.
- **Web**:
  - `PlaterToolbar.tsx` opens Color Painting as the `mmuSegmentation` mode, under Flatten's single-instance rule.
    `gizmos.ts` places no handles for it.
  - A new `ColorPaintingPanel.tsx` renders the "Remap filaments" node: the used-filament swatches from core, the
    "To:" popup, Remap and Reset. Remap takes one undo snapshot, "Remap filament assignments", and calls core. The
    app adds no remap logic of its own.

## Included

- Used filaments of the selected object, from base extruders and painting.
- The remap table, its popup, Remap with one undo entry, and Reset.
- The remapped painting and base extruders in the slice and in the saved project, after undo and redo, and across a
  later slot edit.

## Deferred

- The brush: cursors, seed fill, smart fill, the selector's split-writing side, and the "Filaments" brush row and
  its number-key shortcuts.
- Per-facet colour in the viewport: the object keeps rendering in its base filament colour while the panel names
  the painted filaments.
- Gradient ramps (`get_filament_gradient_ramps`).
- The `EXTRUDERS_LIMIT` (16) notice on opening, and the swatch limit.
- The N key: the toolbar button opens the gizmo.
- Mouse capture while the gizmo is open: the canvas keeps its selection and drag handling.
- The save's `paint_supports`, `paint_seam` and `paint_fuzzy_skin` attributes: a project painted with those is still
  refused.

## Verification

**Native GUI witness.** In OrcaSlicer 2.5.0, `tests/parity/painted-beam/painted-split-beam-on.3mf` was opened, a
third filament added, the object selected, Color Painting opened (N) and "Remap filaments" expanded:

- The row showed filaments 1 and 2.
- After 2 → 3 and Remap, the row showed 1 and 3, and Remap was disabled again.
- The save rewrote these `paint_color` codes and left the object and part `extruder` at 1:

  | Triangle            | Before               | After                  |
  | ------------------- | -------------------- | ---------------------- |
  | base part, 8-11     | `4`, `4`, `481`, `8` | `4`, `4`, `40C1`, `0C` |
  | overlay part, 20-23 | `4`, `4`, `8`, `8`   | `4`, `4`, `0C`, `0C`   |

**The test-time rewrite equals the GUI save.** The tests derive the expected codes from the fixture: decode each
code into its tree, map state 2 to 3, and encode it again, with the extended nibble for states 3 and above. This is
not a text substitution. Run over the fixture, the rewrite gives the GUI save's triangle elements for all 24
triangles with no difference, the two rows above included. So the expected codes are what Native GUI writes, and
the tests commit no Native output.

Failing first, `web/e2e/colourPainting.spec.ts` on that fixture:

1. **Read path.** The opened project's Color Painting lists filaments 1 and 2. Its Save keeps every `paint_color`
   code, and the browser slice equals the Native command-line slice of the saved project, whole G-code.
2. **Remap.** After adding a third filament, 2 → 3 shows the target bubble, Remap lists 1 and 3, and Remap is
   disabled. The saved project's triangle elements equal the test-time rewrite, with the extruders unchanged. The
   browser slice equals the Native slice of the saved project.
3. **Undo.** Undo lists 1 and 2 again and saves the fixture's codes. Redo lists 1 and 3.
4. **Identity is a no-op.** Choosing 2 → 2, or 2 → 3 then Reset, leaves Remap disabled. The undo stack and an
   existing slice are kept.

The Native slices use the saved-project route of `plateFilamentGrouping.spec.ts`: a new runner,
`runner::web_colour_painting`, slices the browser's save with the plater's config lines (`savedGuiConfigLines`).
The browser opens the fixture with the Creality models installed, so the plater selects the system presets the
project names; with none installed it selects project-local presets, whose save the Native command line rejects
with `CLI_PROCESS_NOT_COMPATIBLE` (-17).

## Failure modes

1. **Text substitution instead of re-encoding.** `481` becomes `4C1`, not `40C1`; case 2's codes differ.
2. **The remap lives only in the session's model.** A slice or save reloads the source project, so the rewrite is
   lost; cases 2 and 3 save the old codes.
3. **The remap goes through `set_filament`.** An object write would clear the part overrides that upstream keeps.
4. **Each part maps the object's filament from the start.** A second part on the object's filament maps it again
   under upstream, through the first part's object write.
5. **An identity Apply takes a snapshot.** Case 4's undo stack grows.
6. **Used filaments ignore base extruders or the filament count.** The row differs from the GUI's.
