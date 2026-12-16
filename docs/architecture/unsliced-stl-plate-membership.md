# Plate membership for unsliced imported STL exports

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) rebuilds plate
membership geometrically after loading and arranging an STL. The 3MF writer
emits `<model_instance>` records only for instances held by the plate.

## Native behavior

- `src/OrcaSlicer.cpp:5617` calls `partplate_list.reload_all_objects(false, -1)`
  after loading the model, and `:6089-6093` calls
  `rebuild_plates_after_arrangement` after arranged positions are applied.
- `PartPlateList::rebuild_plates_after_arrangement`
  (`src/slic3r/GUI/PartPlate.cpp:8373-8388`) calls `reload_all_objects`.
  `PartPlateList::reload_all_objects` (`:7490-7542`) obtains each instance's
  `ModelObject::instance_convex_hull_bounding_box(instance)` and tests
  `plate->intersect_instance(obj_id, instance_id, &boundingbox)` (`:7511`).
  Only a true result calls `plate->add_instance(i, j, false, &boundingbox)`
  (`:7514`), inserting the pair into `obj_to_instance_set` (`:4665-4677`).
- `PartPlate::intersect_instance` (`:4619-4638`) tests
  `get_plate_box().intersects(instance_box)` on a printable plate.
  `get_plate_box()` returns `get_build_volume()` (`PartPlate.hpp:600`), the
  printable-area bounding box shifted by the plate origin and expanded by
  `BuildVolume::SceneEpsilon` (`PartPlate.cpp:5255-5273`). A non-printable
  plate uses `is_left_top_of` (`:4645-4660`).
- `PartPlateList::store_to_3mf_structure` carries each plate's
  `objects_and_instances`; `src/libslic3r/Format/bbs_3mf.cpp:8437-8438` reads
  its size, and `:8575-8608` writes `<model_instance>` entries only when
  `!m_skip_model && instance_size > 0`.

## Rust destination

- `crates/ares-core/src/project/export/stl.rs` builds the direct STL project
  and currently emits one unconditional `SavedPlate::plain` instance whenever
  placement is not `Placement::None`.
- Use the geometric assignment already implemented for saved projects by
  `crates/ares-core/src/project/export/saved_presets/plates.rs::assign_geometric`:
  `project::plate_bounds::shape` and `dimensions`, `plate_origin_at`,
  `build_volume`, and `intersects` against the transformed model-part hull box.
  Feed only assigned members into the direct STL plate record.
- Keep the direct route on a single empty-metadata plate. Do not change the
  saved-project plate metadata path or the sliced writers.
- `Placement::Arrange` and automatic placement use the same geometric rule;
  `--arrange 0` (`Placement::None`) retains its empty membership record.

## Included behaviour

- Direct STL `--export-3mf` omits `<model_instance>` when the placed hull box
  does not intersect the translated build volume. A tiny cube placed at the
  origin outside the Snapmaker U1 printable area loses its instance record.
- Instances intersecting the expanded build volume keep their record. This
  includes the default build volume at the origin and arranged cubes on the
  U1 bed.

## Deferred behaviour

- Saved 3MF plate metadata and reassignment, sliced 3MF records, arrangement
  packing, Auto Orient, centering, and placement transforms are unchanged.
- The direct route emits printable plate membership only; routing to an
  unprintable plate and multi-plate direct STL input remain outside this slice.

## Failure modes

- Keeping the unconditional instance list emits an extra `<model_instance>`
  for an off-bed placement.
- Using a center point or the printable polygon without the expanded build box
  misclassifies boxes that partially overlap the build volume.
- Changing the saved-project plate path would alter unrelated saved plate
  metadata.

## Verification

Compare live Native and Ares direct STL exports using stock Snapmaker U1
presets:
- tiny cube with machine, process and filament, with automatic placement and
  with `--arrange 1`, omits the instance record;
- tiny cube with machine and filament, and with process but no filament, omits
  the instance record;
- arranged cube10 with repair, tiny cube with only process and filament on the
  default build volume, and filament-only placement keep their records;
- saved 3MF plate-membership controls remain equal.

Check `Metadata/model_settings.config` and archive member names in both
reference lanes. Complete archive comparisons retain their existing controls.
