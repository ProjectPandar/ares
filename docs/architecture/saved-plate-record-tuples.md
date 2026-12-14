# Saved plate records supply plates, not instance tuples

## Native boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), the
`<plate>` records of `Metadata/model_settings.config` are parsed into
per-plate instance maps with first-wins semantics
(`_BBS_3MF_Importer`, `src/libslic3r/Format/bbs_3mf.cpp:5002`
`obj_inst_map.emplace`, plate emplace at `:4969`); a repeated
(object, instance) tuple does not overwrite the first entry, and a
tuple naming an unknown object is skipped with a warning when the
arrange order is rebuilt (`bbs_3mf.cpp:2466-2499`). The records then
only supply the plate list — count, names, locks, configs — to
`PartPlateList::load_from_3mf_structure`
(`src/slic3r/GUI/PartPlate.cpp:8537`, called from
`src/OrcaSlicer.cpp:4701`), which rebuilds membership geometrically
(`reload_all_objects`, `PartPlate.cpp:7490-7544`, called at `:8690`).
Unknown or repeated instance tuples therefore never refuse a load or
an export upstream.

## Rust destination

Ares currently refuses both shapes in two places, neither of which
exists upstream:

- `project/load/metadata.rs` refuses a repeated (object, instance)
  tuple carrying a nonzero `identify_id` ("repeated plate instance
  identity") while building the saved-label map.
- `saved_plates` (`project/export/saved_presets/plates.rs`) refuses
  any record tuple naming an unknown instance, and any repeated
  tuple that reaches it (the `identify_id == 0` duplicates the loader
  lets through).

This slice removes both refusals, following the importer:

- The loader keeps the first entry per (object, instance) tuple —
  for the saved-label map and for the stored plate instance list —
  and drops later duplicates, mirroring `emplace` first-wins.
- After objects are assembled, plate instance tuples naming unknown
  instances are dropped from the stored plate records, mirroring the
  importer's skip. Every consumer of `PlateMetadata::instances` then
  only sees known, unique tuples.
- `saved_plates` no longer validates tuples at all: records supply
  plate count, names, locks, bed types and filament maps, and
  membership is the geometric assignment from the previous slice.

## Included and deferred behaviour

Included: saved projects whose plate records contain unknown
instance tuples or repeated instance tuples (with any `identify_id`),
on the unsliced export route.

Out of scope: the two corrupt validation fixtures
`print-volume-circle-sparse-*-read-failure.3mf`. They are truncated
archives that fail earlier (`3D/3dmodel.model` missing in Ares;
segfault upstream, exit 139) before plate records are ever
interpreted — a different input class from well-formed archives with
stale tuples, and their behaviour is unchanged here. Repeated plate
IDs and other loader validations are also unchanged.

## Verification

End-to-end cases in both parity lanes against live Native
(`--arrange 0 --export-3mf export.3mf INPUT`): the single-nozzle
tracked project `selected-plate-absent.3mf` with one targeted
in-test edit per case — an unknown instance tuple (object 99), a
repeated tuple with its loaded label, and a repeated tuple with
`identify_id` 0. Member payloads are compared by name,
byte-for-byte per member under the existing export harness
normalization (`compare_archive_members`, with only
`object_record_permutation` for object records), since upstream
split-member order varies between runs.
