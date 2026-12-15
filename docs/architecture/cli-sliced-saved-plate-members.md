# Saved plate members in sliced 3MF exports

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
keeps the printable flag on each build item when reading and writing
`src/libslic3r/Format/bbs_3mf.cpp` (4130-4133,4397,4429,7419-7425,7873-7875).
`PartPlateList::reload_all_objects` assigns each instance to the first
plate intersecting its transformed model-part box
(`src/slic3r/GUI/PartPlate.cpp:4619-4638,7490-7523,8690`).
`PartPlateList::store_to_3mf_structure` copies the sorted object and
instance pairs into the plate data (8450-8454, `src/OrcaSlicer.cpp:7345`).

The model settings and slice information writers iterate this list
(`bbs_3mf.cpp:8580-8605,8823-8873`). A positive loaded identify ID wins
over the allocated ID. Skipping depends on the plate's skipped objects.
For Klipper, Marlin and RepRap on non-BBL printers, the label uses the
object's index on this plate and its copy index within the object. Both
indices advance in source order, even across distinct print transforms.

`ModelInstance::is_printable` and `print_objects_from_model_object`
(`src/libslic3r/Model.hpp:1514`, `PrintApply.cpp:193-225,1974-1980`)
select the printable instances inside the print volume. Only those
PrintObjects contribute first-layer bounds (`OrcaSlicer.cpp:8011-8025`)
and G-code. An unprintable instance can still own a shared mesh.

## Rust boundary

For a full, unarranged saved CLI export of plate 1 from a single-plate
project, use `crates/ares-core/src/project/export/saved_presets/plates.rs`
to assign plate records. Preserve the build flags and count every instance
when allocating IDs in `saved/instances.rs` and `sliced/object_ids.rs`.
Validate captured PrintObject copy counts against printable instances in
`sliced/records.rs`. Feed the ordered plate IDs to both `sliced/member.rs`
and the object entries in `xml/plates.rs`. Keep the existing G-code label
formatter and the printer and flavor checks from the slicing pass.

The new unprintable-instance support requires all copies to be assigned
and fully inside. Keep partial and outside cases outside this admission,
along with forced arrangement, replacement geometry, multi-plate selection
and minimum saves. Leave print scheduling, footprint computation, filament
records and skip-list support unchanged.

## Public verification

Resave the tracked unprintable first object, rotated duplicate,
unprintable first copy and shared mesh with an unprintable owner using
live Native. Compare both CLIs on `--slice 1 --export-3mf` using the same
resave. Check stable reports, build flags and references, split members,
model settings, ordered slice-info object records, first-layer bounds and
G-code exclusion definitions. The rotated copies must keep a single object
ordinal even when the slicer creates two PrintObjects.
