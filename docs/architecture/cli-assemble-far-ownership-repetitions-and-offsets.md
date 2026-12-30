# CLI `--assemble`: far-away ownership, repetition labels, tower brim and source offsets

## Upstream source boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- **No plate owner outside every plate.** `PartPlateList::load_from_3mf_structure`
  (`src/slic3r/GUI/PartPlate.cpp:8537-8690`) rebuilds membership geometrically
  through `reload_all_objects()` (`:7490-7544`), which assigns an instance to
  the first intersecting plate or to the unprintable plate. `OrcaSlicer.cpp:4911-4936`
  replaces `m_models[0]` without touching `partplate_list`, so when the
  original first instance `(0, 0)` lies on no plate the assembled object is on
  no plate at all; the saved plate records keep their metadata and thumbnails
  with no `<model_instance>`.
- **Repetition labels.** `PartPlate::duplicate_all_instance`
  (`PartPlate.cpp:4785-4850`) copies `ModelObject`s with
  `Model::add_object(*object)` (`Model.cpp:649-670`), then sets every printable
  entry's `loaded_id = instance->id().id` (`:4823-4846`). `ModelObject::new_clone`
  (`Model.hpp:152-172`, `Model.cpp:1346-1354`) allocates the object, config and
  layer profile (3 ids), 14 ids per volume (`Model.hpp:1142-1150`,
  `Model.cpp:3072-3085`), the instance (1 id) and another layer profile (1 id):
  `14 * volumes + 5` per clone. After the assembled instance id `L`,
  `OrcaSlicer.cpp:5627,5635` constructs `Model original_model`, the moved
  `m_models` entry constructs its wipe tower, and `_BBS_Backup_Manager`
  (`Format/bbs_3mf.cpp:9208-9255,9380`) constructs its `m_temp_model`: five ids
  before the first clone, so the clone ids are `L + 14*V + 9` then
  `+ 14*V + 5` each.
- **Tower footprint on duplicated plates.** `PartPlate::estimate_wipe_tower_footprint`
  (`PartPlate.cpp:3974-4025`) checks `contain_any_instance_totally`
  (`:4502-4512`), which reads the cached `instance_outside_set` populated by
  `add_instance` (`:4665-4709`). `duplicate_all_instance` inserts new
  `obj_to_instance_set` pairs at `:4815` without updating `instance_outside_set`,
  so the fresh copies count as contained when the tower footprint is sized at
  `OrcaSlicer.cpp:5897`; `estimate_footprint` uses their height for the
  automatic `prime_tower_brim_width=-1` (`GCode/WipeTower.cpp:1736-1749`).
- **Extruder printable area ignores the lower Z bound.**
  `BuildVolume::check_volume_bbox_state_with_extruder_area`
  (`BuildVolume.cpp:503-511`) compares the volume box against
  `extruder_volume.bboxf`, whose `min.z` is set to `-DBL_MAX` (`:171-172`);
  only the upper height and X/Y extents restrict a filament's extruder.
- **Mesh centering sets `source.mesh_offset`.**
  `ModelVolume::center_geometry_after_creation` (`Model.cpp:2793-2808`) stores
  the mesh bounding-box center in `source.mesh_offset` before the 3MF part
  metadata overrides individual axes (`Format/bbs_3mf.cpp:5446-5451`), and
  `ModelObject::add_volume(TriangleMesh&&)` calls it during load
  (`Model.cpp:1402-1413`, `Format/bbs_3mf.cpp:5346`). The saved writer emits
  `source.mesh_offset` as `source_offset_x/y/z` (`bbs_3mf.cpp:8384-8386`).

## Ares destination boundary

- `project/domain/assembly/assemble.rs`: make the owner an `Option<usize>`
  (`ImportScope::Plate(id)` keeps the selected plate; otherwise only
  `placement::geometric_plate_index`). No saved-membership or plate-1 fallback.
  Keep the full plate list and metadata, put the new identity only on
  `Some(owner)`, and leave `cli_assembled_plate_entries` empty when none.
- `project/domain/clone_object.rs`: for CLI-assembled projects seed
  `ObjectIdCounter` at the original instance label + 5 before cloning and keep
  the original instance's labeled id, so `copy_object` produces the upstream
  `id().id` labels for every duplicate; non-assembled saved repetition keeps
  its existing counter.
- `plater/arrange_job/cli/saved_plate.rs`: size the saved plate's tower
  footprint with `use_global_objects = self.project.is_cli_assembled()`,
  matching the stale cached outside set of the upstream duplicate pairs.
- `project_slice/state/manual_filament.rs`: the extruder bbox check has no
  lower Z bound; only `max.z <= height + EPSILON` and the X/Y extents apply.
- `project/export/assemble/package.rs`: seed each part's `source_offset` from
  `volume.local_mesh_center_shift()` and then apply every present per-axis
  `source_provenance.offset`, the same order as `saved_part`.

## Included and deferred

Included: C1 far-away `--assemble --export-3mf` plate ownership, C2 repetition
model labels on assembled saved plates, C3 automatic tower brim/height on
three-object assembled plates, C4 single-plate multi-nozzle filament-map
admission, C5 assembled part `source_offset` axes. Deferred: none in these
paths; the UB3 multi-object/multi-plate assemble export refusal without
`--arrange 1` stays deliberate.
