# Multiple instances per object in saved unsliced 3MF export

## Boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). The unsliced
`--export-3mf` path calls `CLI::export_project` with the whole loaded model
(`src/OrcaSlicer.cpp:8081`, definition `:8377`) and requests
`Silence|WithGcode|SplitModel|UseLoadedId|ShareMesh` (`:8400`, store at
`:8405`). Several instances of one object on a plate is a normal GUI state:
`Plater::increase_instances` (`src/slic3r/GUI/Plater.cpp:19298`) adds copies
with `add_instance(offset_vec, ...)` (`:19315`), Save Project writes the
same strategy (`Plater.cpp:16323`), and the importer recreates one
`ModelInstance` per build `<item>` unbounded
(`_create_object_instance`, `bbs_3mf.cpp:4361`, `add_instance()` at
`:4392`/`:4424`).

The writer emits one plate record per (object, instance): it loops
`objects_and_instances` (`bbs_3mf.cpp:8438`, `:8575`), writing object_id and
instance_id from the pair (`:8580-8581`) and identify_id from the loaded id
under `UseLoadedId`, else the allocated instance id (`:8596-8601`). Build
items likewise come from every instance.

Prior slices deferred exactly this route: "Multiple instances per object"
(`cli-saved-multi-object-export.md:54`,
`cli-saved-multipart-unsliced-export.md:71`,
`cli-saved-multiplate-unsliced-export.md:68`). The sliced route already
admits multiple instances (accepted W5 stack `b101f557ca..4e9f15ab18`),
whose per-instance records this slice reuses rather than paralleling (see
Included). The implementation lands on the B88 tip combining the W6 stack
through `553c0197b0` with that W5 stack; the spec and failing-first tests
were written against `553c0197b0`, and the code commit is rebased onto the
B88 tip before it is written.

## Included

- One-or-more printable, translation-only instances per object on the saved
  unsliced route, under the existing admission (one-or-more loaded plates,
  at least one ordinary part, unpainted meshes). The `instances().len() != 1`
  checks in `export_saved` (`project/export/saved_presets.rs`), in
  `from_saved_project_with_extras` (`project/export/saved.rs`), and in the
  saved-route sharing plan (`project/export/mesh_resources.rs`) are lifted
  for this route only. Per-instance transforms keep flowing through the
  existing `saved_instance` (`project/export/saved/instances.rs`), which on
  the B88 base already takes each instance independently (the W5 rotated
  second-instance commit `acbed694f5` removed its count parameter and
  count gate); the unsliced non-translation refusal there stays, so affine
  instances remain refused on this route.
- Plate grouping becomes per-instance: a loaded plate record's
  `(object_id, instance_id)` tuple resolves to that object's instance at
  that ordinal — not `instances()[0]` — with per-instance seen tracking and
  that instance's loaded identify id (or allocated label where none was
  saved), mirroring `bbs_3mf.cpp:8575-8605`. Only the first listed instance
  of an object on a plate carries a loaded id upstream (`obj_inst_map`
  emplace keeps the first entry per object, `bbs_3mf.cpp:5002`, assigned
  at `:2498`); later instances write their allocated instance id
  (`:8596-8601` fallback), which the loader already models, so the writer
  reads the loaded label only. Objects no plate
  record lists are placed geometrically per instance (first intersecting
  plate, `PartPlate.cpp:7490-7544` as already ported), with the hull box
  taken over that instance's transform.
- Instance records reuse the sliced route's per-instance shape from the W5
  stack: `SlicedMembers.object_ids` triples
  `(model_index, source_instance_index, identify_id)` built by
  `sliced/records.rs::sorted_object_ids` (`acbed694f5`), whose ordinals are
  source instance indices in instance order (`bbs_3mf.cpp:8828-8845`, the
  ordering `xml/plates.rs::object_entries` also follows). `SavedPlate`
  instances become the same triples and the unsliced plate writer consumes
  them directly, replacing the hardcoded instance_id `0` in
  `xml/plates.rs`. No parallel unsliced record path is added; build items
  already loop every instance (`project/export/xml.rs`).
- Single-instance output is byte-identical to before on this route.

## Deferred

- Affine/rotated multiple instances on the unsliced route (GUI copies of a
  rotated instance), and multipart objects with non-translation transforms.
- Non-ordinary volumes on the unsliced route, painted facets, parametric
  shapes, per-part options beyond the extruder override and source
  provenance, and custom-gcode-per-layer members.
- Any sliced-route admission or parity change, and the separate
  retained-settings `project_settings.config` refresh (still held).

## Public verification

Generate the two-instance input at test time with live Native by
round-tripping the tracked `tests/parity/plater-scale/two-instances.3mf`
seed (one ordinary part, two translation-only instances; no committed
Native output), plus the seed directly. Run both executables with
`--arrange 0 --export-3mf` and compare whole archives (3D/Objects/*.model
and model_settings object records unordered, the rest strict), and keep
the existing saved unsliced cohort green in both lanes.
