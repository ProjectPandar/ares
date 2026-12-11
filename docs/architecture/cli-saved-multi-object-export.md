# Saved multi-object projects in unsliced CLI 3MF export

## Boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), the unsliced
`--export-3mf` action calls `CLI::export_project` with the whole loaded model
(`src/OrcaSlicer.cpp:8081`), which hands it to `store_bbs_3mf` with the
`SplitModel|UseLoadedId|ShareMesh` strategy (`src/OrcaSlicer.cpp:8377-8405`).
The exporter in `src/libslic3r/Format/bbs_3mf.cpp` is multi-object throughout:
`_add_model_file_to_archive` (`:7159`) iterates `model.objects` (`:7337`) assigning
consecutive resource IDs and one split object file per object;
`_add_model_config_file_to_archive` (`:8296`) iterates every object record
(`:8306` — the `ObjectToObjectDataMap` at `:6218` is keyed by object pointer, so
record order is address-dependent) writing each object's own config, including
its `extruder`, and one part record per volume; plate instances are written per
object/instance at `:8576-8608` using the loaded ID under `UseLoadedId`
(`loaded_id > 0`) and otherwise the instance's allocated ID;
`_add_build_to_model_stream` (`:7854`) writes one build item per instance.

## Included

Admit saved projects with one plate and more than one object on the unsliced
route, when every object has exactly one printable instance and one ordinary
part, under the existing single-nozzle and saved-settings composition. The
geometry collection (`project/export/saved.rs`) and the package writer
(`project/export.rs::write_package`) already iterate all objects; this slice
removes the single-object restriction in `export_saved`
(`project/export/saved_presets.rs`) and its single-object assumptions:

- plate instance records carry one `(model_index, identify_id)` pair per object,
  sourced from each loaded instance (`saved_identify_id`), replacing the single
  `saved_instance_id` threaded to `xml/plate.rs`;
- each object's `extruder` metadata in `model_settings.config` comes from that
  object's loaded region overrides instead of a hardcoded `1` on this route.
  The same source fixes the single-object path: a one-object project whose
  saved extruder is 2 keeps 2 under Native and was rewritten to 1 here
  (`geometry.rs::cli_object_metadata`).

## Deferred

- Cross-object shared-mesh dedupe on the unsliced route. Native's `ShareMesh`
  strategy (`src/OrcaSlicer.cpp:8400`) reuses an earlier object's mesh resource
  when later volumes share the mesh pointer with equal facet annotations
  (`src/libslic3r/Format/bbs_3mf.cpp:7365-7400`): the later object writes no
  mesh resource and its components point at the owner's path and ID. The
  unsliced writer currently writes one mesh per part; generalizing the
  sliced route's `MeshResources` plan to multiple objects is the next slice.
  The `two-objects.3mf` fixture (identical meshes, layer-height profile)
  witnesses that deferral and is not part of this slice.
- The retained-filament `project_settings.config` refresh on this route is a
  separate premise (saved-route catalog refresh); whole-archive witnesses here
  use fixtures whose settings already match after that premise lands, or are
  scoped to the members this slice changes. No preset shaping in tests.
- Multiple plates, multiple instances per object, and multiple parts per object
  on the unsliced route.
- The no-loaded-ID allocation sequence for projects whose instances carry no
  saved identify ID beyond the existing single-object fallback.
- Non-translation instance transforms, painted meshes, modifier/support/other
  volume subtypes, and auxiliary archive members beyond the already-admitted
  sets.
- Any change to the sliced `--export-3mf` route.

## Public verification

Generate the saved inputs at test time with live Native (shaped BBL system
presets, two distinct tracked STLs for the multi-object case, two filament
slots for the extruder case), rewrite the saved object `extruder` metadata to
2 in the shape a GUI save writes, and run both executables with
`--arrange 0 --export-3mf <out> input.3mf` (no `--slice`). Compare whole
archives with `export_3mf::compare_archive_members`: ordered member list and
per-member byte equality, with object records in
`Metadata/model_settings.config` compared unordered (the pointer-keyed map
rule above), the split-object member block sorted (upstream writes it from a
parallel loop, `bbs_3mf.cpp:7472`, so its order varies between runs), and
everything else strict. All cases run in both the official and seeded lanes.
