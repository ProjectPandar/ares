# Plater menu commands: selection and plate duplication

The web plater's Edit and plate menus follow OrcaSlicer 2.5.5:

- **Select All** (`Selection::add_curr_plate`, `Selection.cpp:477-494`): selects every volume
  whose instance is on the current plate; an object whose instances are all on the plate is one
  whole-object selection, otherwise its plate instances are selected individually. The snapshot
  `Selection-Add Curr Plate All!` ends in `!` and is selection-only
  (`snapshot_modifies_project`, `UndoRedo.hpp:96`), so it is not an undo row.
- **Select All Plates** (`Selection::add_all`, `Selection.cpp:685-715`): selects every model
  object across all plates, except when the selection already covers every volume. The snapshot is
  `Selection-Add All!` (selection-only).
- **Deselect All** (`Selection::remove_all`, `Selection.cpp:713-730`): clears the selection with
  `Selection-Remove All!` when non-empty.
- **Duplicate Current Plate** (`Plater::duplicate_plate`, `Plater.cpp:23698-23709`,
  `PartPlateList::duplicate_plate`, `PartPlate.cpp:6708-6737`): appends a plate through
  `PartPlateList::create_plate(true)`, copies every object with an instance on the source plate
  with fresh object, volume and identify ids, assigns all copied instances to the new plate and
  shifts them by the plate-origin difference. Like the original it takes no snapshot; the current
  plate stays unchanged.

The selection targets, menu enabled rules and keyboard shortcuts (Ctrl+A, Ctrl+Shift+A, Esc) live
in `web/app/src/state/selection.ts`, `web/app/src/shell/EditMenu.tsx` and
`web/app/src/sidebar/PlateMenu.tsx`; plate duplication is `PlaterSession::duplicate_plate` in
`crates/ares-core/src/plater/session/plates.rs`, exposed as `duplicatePlate` in the WASM plater
and `web/app/src/state/plates.ts`.
