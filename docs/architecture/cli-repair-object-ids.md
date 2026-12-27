# Repaired volumes advance the sliced print-object id

## Decision

`ModelVolume::repair` (`Model.cpp:3029-3047`) calls `set_new_unique_id()` when
the mesh repair actually modified a volume, and one volume id allocation is
14 `ObjectBase` ids (`Model.hpp:1142-1150`: volume, config, four facet sets,
eight texture-displacement layers). A closed mesh that repair leaves unchanged
does not advance the id counter.

Ares already advanced `Project::cli_loaded_object_id` for repaired volumes,
but the sliced 3MF export's print-object id calculation in
`project/export/sliced/object_ids.rs` ignored that increment, so
`Metadata/plate_1.json` object ids were lower by 14 per repaired volume.

## Ares boundary

Track the repair allocation separately on `Project`
(`cli_repair_id_offset`) when `repair_volumes` repairs a volume, carry it
through sliced copies and `SavedModel`, and add it to every sliced
print-object id calculation:

- saved sliced single-plate and selected-plate export (using the transformed
  project that has already applied the ordered `Repair` transform);
- plain 3MF, OBJ, AMF, DRC, STL, and list sliced export through the captured
  `SlicedArchive`/`SavedModel`;
- assembled/list sliced export;
- arranged multi-plate sliced export.

The repair offset is zero when repair does not change a mesh.

## Verification

Parity tests slice and export a 20×20×10 box with one missing triangle through
OBJ, AMF, plain 3MF, saved 3MF, and a mixed list with `--repair --slice 1
--export-3mf`, comparing `Metadata/plate_1.json` object ids with Native.
