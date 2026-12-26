# Multi-STL Overflow Unsliced 3MF Export Plate Records

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:5619-6094`: Global CLI arrangement (`PartPlateList::arrange_all`) packs multiple positional STL inputs across as many plates as required, translating overflow objects to the grid origins of Plate 2, Plate 3, and beyond.
- `OrcaSlicer/src/OrcaSlicer.cpp:8070-8110` and `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8450-8540`: Exporting an unsliced 3MF writes one `<plate>` entry per plate in `PartPlateList` into `Metadata/model_settings.config`, recording every geometrically assigned `<model_instance>` for each plate (`PartPlate.cpp:7490-7544`).

## Rust Destination Boundary

- `crates/ares-core/src/project/export/stl.rs`: In `export_imported_stl_models_3mf_with_custom_gcodes`, build `project.plates().len().max(1)` `SavedPlate::plain` entries and populate their instances via `assign_geometric(&project, &mut plates)` instead of hardcoding a single `SavedPlate`.

## Included Behavior

- Emitting all arranged `<plate>` records (`plater_id` 1..=N) in `Metadata/model_settings.config` when multiple STL inputs overflow onto 2 or 3 plates during unsliced `--export-3mf` (under `--arrange 1`, default auto-arrange, `--allow-rotations=1`, with or without `--load-settings`).
- Preserving empty `saved_plates` when `--arrange 0` (`Placement::None`) disables plate assignment (`OrcaSlicer.cpp:4699`).

## Deferred Adjacent Behavior

- Preserving unselected overflow plates during single-plate sliced export (`--slice N --export-3mf`), addressed separately in the sliced multi-STL export slice.
- Non-STL multi-format (`OBJ`/`AMF`) mixed export routes.
