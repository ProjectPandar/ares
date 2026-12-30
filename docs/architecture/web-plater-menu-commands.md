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

## Rename, plate name, order, orientation, clone and cut info

- **Rename object/part** (`ObjectList::update_name_in_model`, `GUI_ObjectList.cpp:1200-1290`;
  `ObjectList::rename_item`, `:6418-6439`; `GUI_Factories.cpp:1058-1065`): the object menu's
  Rename, F2 and double-clicking a list name open the `Renaming` dialog (`Enter new name:`).
  Empty text cancels; characters `<>:/\\|?*"` show the illegal-name warning. An object rename
  also renames its only volume; snapshots are `Rename Object` / `Rename Part`.
- **Edit Plate Name** (`GUI_Factories.cpp:2738-2768`; `PlateNameEditDialog`,
  `PlateSettingsDialog.cpp:696-753`; `Plater.cpp:24054-24073`): the plate menu opens the
  `Edit Plate Name` dialog; Plate Settings has the same `Plate name` field. The snapshot is
  `Rename Plate`; the session's plate name is the single source, written as `plater_name`
  metadata on save and in slice edits (including added plates and plates moved by deletion),
  and shown as `Plate N (name)` in the list. Renaming drops the plate's finished G-code and
  re-slices the current plate only when a string/strings template other than `filename_format`
  mentions `plate_name` (`PartPlate.cpp:4372-4394`); otherwise the finished result stays valid.
- **Order By** (`GUI_Factories.cpp:2026-2053`; `GUI_ObjectList.cpp:7097-7160`): the plate menu's
  `Order By` submenu has `Name` (`wxCmpNaturalGeneric`: whitespace/punctuation, digit and
  letter/symbol runs, numeric digit runs, collated case-insensitive letters with lower case
  before upper case as the final tie-breaker), `Filament` (object extruder, default 1),
  `Height` (first instance bounding-box max Z) and `Size` (first instance bounding-box volume),
  for the current plate and for `All Plates` when there is more than one plate. Sorting is
  stable within the slots the plate(s) already hold and flips to descending when ascending
  already holds. The snapshot is `Object order changed`, only when the order changes.
- **Auto Rotate** (`GUI_Factories.cpp:2022-2030`; `Plater.cpp:14590-14597`): the plate menu's
  Auto Rotate calls the existing current-plate `auto_orient`; the snapshot name is `Orient`.
- **Clone on an instance row** (`GUI_Factories.cpp:2375-2385, 2393-2402`; `MainFrame.cpp:3372-3380`):
  the object menu's Clone is shown for object and instance rows; an instance row opens the
  Clone dialog for that instance only, an object row for all its instances. The snapshot is
  `Selection-clone`.
- **Invalidate cut info** (`GUI_Factories.cpp:1676-1697`; `GUI_ObjectList.cpp:3719-3748`;
  `Model.cpp:2115-2120`): shown at the top of the object menu only for a cut object; clears
  the cut identity and every volume connector on all objects sharing it (`CutObjectBase::is_equal`,
  `ObjectID.hpp:193`: id, check_sum and connectors_cnt). Snapshot `Invalidate cut info`; saved
  `Metadata/cut_information.xml` is omitted when empty.
  Core additions for the cut owner: `Project::invalidate_cut(object)` and
  `PlaterSession::invalidate_cut(object)`, exposed as wasm `invalidateCut`.
