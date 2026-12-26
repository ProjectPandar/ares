# Empty-Plate Membership Reload Parity

## Upstream Source Boundary

- `OrcaSlicer/src/slic3r/GUI/PartPlate.cpp:8537-8696` (`PartPlateList::load_from_3mf_structure`):
  - Parses saved `<plate>` entries from `Metadata/model_settings.config` (`:8562-8563`), even when a `<plate>` record contains no `<model_instance>` entries.
  - Always finishes with `ret = reload_all_objects();` (`:8693`), assigning model instances to plates by bed bounds.
- `OrcaSlicer/src/OrcaSlicer.cpp:4701, 6480-6515`:
  - Before slicing a plate with a prime tower enabled, `plate->estimate_wipe_tower_polygon` inspects the plate's assigned instances (including `mmu_segmentation_facets` painted extruders) and clamps `wipe_tower_y` inside the printable area when needed.

## Ares Destination Boundary

- `crates/ares-core/src/plater/initial_plate.rs` (`initialize_slice_plates`):
  - When `!project.plates().is_empty()` and every loaded plate has an empty instance list, call `reload_slice_plate_membership(project)` instead of returning early so loaded model instances are assigned to their plates before `fit_slice_wipe_tower` runs.

## Included and Deferred Behavior

- **Included**: Reloading plate instance membership when a 3MF defines `<plate>` records without `<model_instance>` entries, preserving off-bed `"no suitable objects"` rejection while allowing in-bed painted objects to clamp prime tower placement identically to upstream.
- **Deferred**: No changes to explicit `<model_instance>` plate assignments, multi-plate selection, or `PartPlateList::arrange` behavior.
