# Saved-project plate membership is geometric, not recorded

## Native boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), the
headless CLI load of a saved project parses the `<plate>` records of
`Metadata/model_settings.config` into per-plate instance maps
(`_BBS_3MF_Importer`, `src/libslic3r/Format/bbs_3mf.cpp:4969,5002`,
copied to `plate_data_list` at `:2416-2464`), but plate membership is
then rebuilt geometrically: `PartPlateList::load_from_3mf_structure`
(`src/OrcaSlicer.cpp:4701`) creates the plates from those records
(count, names, locks, configs) without taking membership from them
(the insert is commented out, "we will rebuild later",
`src/slic3r/GUI/PartPlate.cpp:8562-8563`) and ends with
`reload_all_objects()` (`PartPlate.cpp:8690`).

`reload_all_objects` (`PartPlate.cpp:7490-7544`) clears all
membership and assigns each instance to the first plate (index
ascending) whose build volume intersects the instance's convex-hull
bounding box (`PartPlate::intersect_instance`, `:4619-4638`;
`get_plate_box` is the build volume, `PartPlate.hpp:600`), else to
the unprintable plate, which is never written into a plate block.
`--arrange 0` (`need_arrange=false`, `OrcaSlicer.cpp:5051-5062`) does
not change this: the rebuild is part of load, before any arranging.
On export, `store_to_3mf_structure` (`PartPlate.cpp:8422`) writes
each plate's `std::set` of (object, instance) pairs in sorted order
into the plate records `_add_model_config_file_to_archive`
(`bbs_3mf.cpp:8296`, called at `:6834`). A plate emptied by
reassignment is still written, empty.

## Rust destination

`saved_plates` (`project/export/saved_presets/plates.rs`) is the one
membership function for saved-project export (its only caller is the
unsliced saved route in `saved_presets.rs` today; the change belongs
inside it, not in a CLI-only branch, so every route through it gets
the same assignment). It currently groups instances by the saved
plate records (`project.plates()`) and geometrically places only
instances no record lists (`assign_unlisted`), porting the upstream
rebuild for the unlisted subset. This slice extends that geometric
assignment to every instance:

- Each instance is assigned to the first plate whose build volume
  intersects its hull box, reusing the existing placement helpers
  (`instance_bbox`, `plate_origin_at`, `compute_colum_count`,
  `plate_dimensions`). Instances intersecting no plate stay
  unassigned, as unlisted instances already do.
- Instances are pushed in model order (object index, then instance
  index), which is the order upstream's `std::set` of pairs iterates
  on export.
- The records still supply plate count, names, locks, bed types and
  filament maps, and the unknown/repeated instance-tuple refusal is
  unchanged in this slice (measured separately afterwards).

## Included and deferred behaviour

Included: unsliced saved `--export-3mf` for saved projects whose
recorded plate membership disagrees with geometric placement,
including plates emptied by reassignment.

Deferred, keeping current behaviour: the unknown/repeated
record-tuple refusals (whether upstream accepts such inputs is
measured separately after this slice, without code change here), and
multi-nozzle projects, which stop earlier at
`project_settings::require_single_nozzle` and cannot witness
membership until that check is lifted.

## Verification

End-to-end case over the tracked saved project whose recorded
membership disagrees with geometry
(`tests/parity/object-layer-profiles/selected-plate-absent.3mf`),
run unedited in both parity lanes against live Native with
`--arrange 0 --export-3mf export.3mf INPUT`. Member payloads are
compared by name (upstream split-member order varies between runs),
byte-for-byte per member under the existing export harness
normalization (`compare_archive_members`, with only
`object_record_permutation` for object records); on this input only
`Metadata/model_settings.config` differs today. The sibling
`selected-plate.3mf` shows the same membership divergence but also
the separate pre-existing split-member ordering gap, so it cannot
witness membership under an ordered compare yet.
