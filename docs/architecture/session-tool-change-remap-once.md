# Plate tool changes after a filament Delete: remap once, not again at slice time

Deleting a filament slot renumbers the plate tool-change ticks once. Upstream edits the model in place and slices
the model as it stands. The web session also remaps the live ticks once, but its slice rebuilds the project from
the loaded input and replays every slot change over ticks that already carry the new numbers. The replay is a
second remap: a tick that moved to the removed number is dropped. This slice makes the replay apply only to the
loaded input's own ticks.

## Source boundary

OrcaSlicer v2.5.0 `40ecc66f7`. Paths are relative to `src/`.

- **The Delete.** `Sidebar::delete_filament` (`slic3r/GUI/Plater.cpp:5839-5891`) shrinks the filament presets,
  then calls `Plater::on_filaments_delete` once (`:5882`).
- **The tick remap.** The "update customize gcode" block of `Plater::on_filaments_delete`
  (`slic3r/GUI/Plater.cpp:21504-21519`) walks `Model::plates_custom_gcodes` in one pass:
  - without a replacement, it erases each `ToolChange` on the deleted filament (`:21506-21511`);
  - it decrements every `ToolChange` whose `extruder` is above the deleted filament (`:21516-21518`).
- **Adding a tick.** Change Filament on the layer slider stores the `ToolChange` with the filament number shown
  at that time (`slic3r/GUI/Plater.cpp:8195-8215`). A tick added after a Delete already uses the new numbers.
- **The slice.** Nothing replays the remap. The slice reads `plates_custom_gcodes` as the model holds it.

## Ares mismatch

- The live Delete remaps once, as upstream does:
  - `PlaterSession` applies the change to its project (`crates/ares-core/src/plater/physical_slots.rs:296`).
  - That reaches `Project::remap_slot_references` (`crates/ares-core/src/project/domain/slot_references.rs:10-37`),
    which remaps the ticks at `:29-32` through `remap_tool_change` (`:39-55`).
  - The change is also recorded in `slot_remaps` (`physical_slots.rs:306`).
- The session slice rebuilds the project with `Project::apply_plater_edits(session.edits())`:
  - `PlaterSession::edits` (`crates/ares-core/src/plater/session/edit_state.rs:72`) puts the live ticks into the
    edits. Those ticks already carry the new numbers.
  - `apply_plater_edits` (`crates/ares-core/src/project/domain/plater_edits.rs:56-58`) sets them before it
    replays `slot_remaps` (`:75-77`), so the replay remaps them a second time.
- Only the ticks are hit. The other live values in the edits are applied after the replay: the filament and paint
  edits (`:78-79`), the added objects (`:112-124`) and the plate sequences (`:161-163`). `PlaterSession::edits` is
  the only builder that sets `plate_custom_gcodes`.
- The save writes the live project, so a saved project carries the right ticks. The CLI does not replay edits.

Measured on the three-filament X1C cube with one `ToolChange` to filament 3 at 4 mm, after Delete of slot 2:

- The Native GUI saves the tick on filament 2. The Ares live session and its save also hold filament 2.
- Native CLI, in the official and seeded lanes, slices the Ares save with both filaments.
- Ares slices the same save, reopened, identically.
- The Ares live session slice drops the tick and prints on filament 1 only, a 255-line difference.

## Decision

`apply_plater_edits` sets `plates_custom_gcodes` from the edits after the slot-change replay. The replay still
renumbers the ticks loaded with the input, and the edits' live ticks then replace them. That is the state
upstream slices. The code change moves one block; it adds no branch and reorders nothing else.

## Tests

`web/e2e/sessionToolChangeRemapOnce.spec.ts` runs each case once per lane. In each case the browser saves the
project and slices plate 1. The expected G-code is Native CLI (`orcaPlate`) in that lane on the browser's save.
The CLI can reach this oracle because the save holds the ticks. The CLI prints the four config groups the save does
not store (`OrcaSlicer.cpp:3202-3205`); `withoutCliGroups` drops a group line only when the save lacks that key and
every Native entry in it is empty, as the other plater comparisons do. No other line is normalized.

- **Tick loaded with the project.**
  - Input: `tests/parity/session-tool-change-remap-once/x1c-cube-tool-change-to-3.3mf`.
  - Steps: open it, then slot 2 → Delete.
  - The browser save's tick must equal the tick in the committed Native GUI save of the same steps,
    `x1c-cube-tool-change-after-delete-2-gui.3mf` (filament 2). Nothing more is compared with the GUI save,
    because the GUI recomposes its config from its own presets when it saves.
- **Tick added after the Delete.**
  - Input: the three-colour cube from `mixedFilamentProject.ts`, with no ticks.
  - Steps: slot 2 → Delete, slice, then Change Filament → Filament 2 on a layer of the slider.
  - The browser save must hold that tick on filament 2.

Both cases fail before the code change: the replay drops the tick.

## Deferred

- **The Merge (replacement) branch of the same upstream lines.** Upstream's quirks there are declined by
  `web-physical-filament-slots.md`, and this slice does not measure that branch.
- **Two header keys in the Native GUI save.** `compatible_machine_expression_group` and
  `compatible_process_expression_group` are composed by the GUI into its save, and this slice does not touch them.
