# Non-ordinary volumes in saved unsliced 3MF export

## Boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). On the
unsliced `--export-3mf` route the writer emits every volume with its own
type string and no volume-type restriction: the stored type is the
volume's type unless it is a precise-seam volume
(`src/libslic3r/Format/bbs_3mf.cpp:8343-8344`), and the part record then
carries the volume's own config keys (`bbs_3mf.cpp:8395-8400`). The type
strings are `normal_part`, `negative_part`, `modifier_part`,
`support_enforcer` and `support_blocker` (`src/libslic3r/Model.cpp:2942-2949`);
the importer maps them back and defaults unknown strings to a model part
(`Model.cpp:2914-2922`, `:2938`). Mesh-resource sharing is keyed by mesh
pointer over every volume without a type restriction
(`bbs_3mf.cpp:7365-7400`): a volume whose mesh pointer was already seen
with equal facet annotations reuses the owner's resource, otherwise it
allocates a fresh one and becomes the owner (`:7371-7392`). The importer
recreates sharing from the component subobject id unless a `mesh_shared`
part key overrides it (`bbs_3mf.cpp:5247-5260`, `:5277-5353`).

Prior slices admitted ordinary parts only on this route (multipart,
multi-plate, multi-instance and affine instances); their Deferred lists
name non-ordinary volumes. Ares refuses them at
`crates/ares-core/src/project/export/geometry/saved_part.rs:15-24`: any
volume that is not a model part is refused unless the full CLI slice
route admits it (parameter modifier, negative and support enforcer
only), so all four non-ordinary types exit 243 (`expected ordinary model
parts`) on the unsliced route although Native writes them unchanged.
The sliced branch already carries the loaded part options for the three
admitted types (`saved_part.rs:27-38`); support blockers never reach it.
Separately, the sharing plan aborts as a whole when any volume is not an
unpainted split part (`crates/ares-core/src/project/export/mesh_resources.rs:61`,
`slot_for(...)?`), so on a mixed object Ares would allocate fresh
resources for every part where Native still shares the ordinary ones.

## GUI reachability of the measured shapes

Each measured input is a state the GUI save writes:

- Add a support blocker, support enforcer, modifier or negative part.
  These are first-class add-volume menu items on any selected object
  (`src/slic3r/GUI/GUI_Factories.cpp:371-375`: "Add Negative Part",
  "Add Modifier", "Add Support Blocker", "Add Support Enforcer"), so a
  saved project carrying one on a multipart object is routine.
- Clone, then add a support enforcer. Cloning shares the mesh pointer
  (`Selection::paste_objects_from_clipboard` copies the object with its
  shared mesh, `src/slic3r/GUI/Selection.cpp:3322`), and the writer
  reuses the owner's resource for the clone's ordinary part
  (`bbs_3mf.cpp:7371-7392`) even when the cloned object also carries a
  support enforcer volume of its own.

## Included

- On the unsliced route, parameter-modifier, negative, support-enforcer
  and support-blocker volumes are admitted. The sliced route keeps its
  admission exactly: the same three types on the full CLI slice route,
  support blockers still refused there, and the sliced-only `mesh_stat`
  emission unchanged. The options-carrying branch gains support
  blockers (reachable on the unsliced route only) and carries the loaded
  part options on both routes, as the sliced branch already does.
- Mesh sharing on the saved route follows the upstream per-volume rule:
  a volume that is not an unpainted split part (a non-ordinary volume, a
  painted part, or an unsplit part) keeps a fresh slot instead of
  aborting the whole plan, mirroring the selection-scope plan. The
  sliced route keeps aborting to no plan. Measured against Native: a
  cloned shared-mesh object plus a support enforcer volume still reuses
  the owner's resource for its ordinary part in both lanes, while the
  enforcer allocates its own resource.
- Measured shapes: a two-part object plus one volume of each
  non-ordinary type, and the cloned shared-mesh object plus a support
  enforcer volume.

## Explicit source metadata on auxiliary volumes

The importer reads each volume's source filename, object and volume
indices, offsets and unit flags (`bbs_3mf.cpp:5440–5455`). Only model
parts with an empty source filename receive a fallback filename and
missing indices (`bbs_3mf.cpp:2360–2374`). When a filename is present,
the exporter writes its basename, both indices and the three offsets
regardless of volume type (`bbs_3mf.cpp:8374–8387`).

For unsliced saved projects, apply the loaded source in
`project/export/geometry/saved_part.rs` before returning a parameter
modifier, negative volume, support blocker or support enforcer. Reuse
`Part::apply_loaded_source` and `Part::strip_source_directory`. A helper
with no source file keeps the filename empty. Leave the model-part
fallback, XML writer, sliced exports, repair, paint and placement unchanged.

Compare all archive members, including the full model settings, after
Native resaves the `painted-fuzzy` projects for modifier settings, negative
volume, support blocker and support enforcer.
Run each comparison with and without `--repair` in both lanes.

## Deferred

- Support blockers on the sliced route (still refused), precise-seam
  volumes (load-invalid; upstream writes them as a stored modifier type
  plus a dormant type key), painted facets, parametric shapes, and
  per-part options beyond the loaded options carried here.
- Affine instances of objects carrying non-ordinary volumes (the
  build-transform predicate is unchanged and not measured here).
- The retained-settings `project_settings.config` refresh.

## Public verification

Generate each input at test time with live Native by round-tripping a
tracked seed carrying the shapes above (no committed Native output).
Run both executables with `--arrange 0 --export-3mf` (no `--slice`) and
compare whole archives (3D/Objects/*.model and model_settings object
records unordered, the rest strict), in both lanes, failing-first on
the final tests. The sliced cohorts run in both lanes against the tests
base to show zero P->F and no newly admitted sliced shape.
