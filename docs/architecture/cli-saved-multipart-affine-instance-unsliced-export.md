# Affine instances of multipart objects in saved unsliced 3MF export

## Boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). On the
unsliced `--export-3mf` route the writer emits one build item per instance
carrying the instance's full matrix, with no volume-count restriction
(`src/libslic3r/Format/bbs_3mf.cpp:7421-7425`, emitted at `:7874`), and
the importer accepts any finite invertible affine instance matrix
(`bbs_3mf.cpp:4464-4472`). Per-part data is written separately from the
instance matrix: each volume's own matrix goes to its component record
and each part record carries its config keys (`bbs_3mf.cpp:7528-7564`,
`:8338-8340`), so instance and volume transforms compose across two XML
levels, never inside one matrix. The importer fold that moves a volume
offset into the build matrix applies to single-volume objects only
(`bbs_3mf.cpp:2337-2358`); multipart volume transforms are preserved
per volume.

Prior slices admitted multipart objects at translation-only transforms
(`cli-saved-multipart-unsliced-export.md`) and affine instances of
single-part objects (`cli-saved-affine-instance-unsliced-export.md`;
their Deferred lists name multipart objects with non-translation
transforms). Ares refuses the combination at
`crates/ares-core/src/project/export/saved/transform.rs`:
`supports_build_transform` destructures exactly `([volume], [part])` and
returns false for any other count, so an affine instance of a two-part
object exits 243 (`saved model metadata or transforms`,
`crates/ares-core/src/project/export/saved/instances.rs:11-18`) although
Native exports it unchanged.

## GUI reachability of the measured shapes

Each measured input is a state the GUI save writes:

- Merge, then rotate or scale. Joining selected objects into one
  multipart object is `ObjectList::merge`
  (`src/slic3r/GUI/GUI_ObjectList.cpp:3250-3256`): every selected volume
  is copied into the new object. Rotating about Z and uniformly scaling
  are Object Manipulation states (`change_rotation_value`,
  `src/slic3r/GUI/Gizmos/GizmoObjectManipulation.cpp:351`;
  `change_scale_value`, `:408`), applied to the whole instance
  (`Selection::rotate` / `Selection::scale`,
  `src/slic3r/GUI/Selection.cpp:1343`, `:1475`; the gizmo writes
  `set_instance_transformation`, `GizmoObjectManipulation.cpp:586-595`),
  independently of how many volumes the object holds.
- Duplicate, then rotate or scale. `Plater::increase_instances` copies
  scaling factor and rotation to the new instance
  (`src/slic3r/GUI/Plater.cpp:19315`), producing a second build item and
  plate record for the same multipart object.
- Saved Z offset. Drop-to-bed writes offset Z `-min_z`
  (`ModelObject::ensure_on_bed`, `src/libslic3r/Model.cpp:1896-1917`,
  default `allow_negative_z=false`, `Model.hpp:519`). The measured
  object spans local Z 0..10 before transformation. A Z rotation leaves
  the extent unchanged (`min_z` stays 0), and a uniform 150% scale maps
  it to 0..15 (`min_z` stays 0), so on-bed placement writes offset Z 0
  for both the rotated and the scaled shapes — the Z the GUI saves. (The
  single-volume scaled cube of the previous slice spans -5..5 locally,
  hence its Z 7.5; that offset comes from its centered local extent, not
  from scaling an on-bed extent.)

## Included

- On the unsliced route, a non-translation-only instance of a multipart
  object is admitted when every volume/part pair satisfies the existing
  per-part conditions of `supports_build_transform`: the volume and its
  source transform carry no linear part (below), the volume name is a
  safe package name, the part record matches the volume id, part options
  follow the count/route split below, the part has no parametric shape, and its retained metadata  is recognized source provenance; the object-level conditions
  (auto-drop setting, module, supported extruder options) and
  `native_invertible_affine` are unchanged. The `([volume], [part])`
  destructure becomes a per-pair conjunction over zipped volumes and
  parts, so a count mismatch still refuses. Part options stay
  empty-required for single-part objects and on the sliced route; only
  multipart unsliced parts may carry extruder entries, which the part
  writer re-emits from the volume override.
- Volume-transform condition, by count. For a single volume the exact
  identity requirement is kept: the importer folds a lone volume's
  offset into the instance (`bbs_3mf.cpp:2337-2358`), so a nonzero
  single-volume offset is not a state the writer round-trips. For
  multipart objects no fold happens, and the loaded volume transforms
  are translations only (component translations over centered meshes;
  the part `matrix` metadata carries the same translation): the linear
  parts must be identity for both the volume transform and its source
  transform, while translation components pass through verbatim, as
  they already do on the translation-only route. Keeping the linear
  parts identity also keeps the composed part matrix
  (`transform.then(source_transform)`) order-insensitive.
- The sliced route keeps its existing admission: the generalized
  predicate is applied for multipart objects on the unsliced route only,
  gated on the route's own full-slice flag, so no multipart affine shape
  is newly admitted (or refused differently) when slicing. A
  single-volume object follows the pre-existing predicate on both
  routes, unchanged.
- Measured shapes: two-part object rotated 45 degrees about Z; two-part
  object uniformly scaled to 150% at on-bed Z 0; two instances with the
  second rotated 30 degrees about Z; two instances with the second
  uniformly scaled to 150% at on-bed Z 0.

## Deferred

- Part-level non-identity-linear volume transforms inside a multipart
  object, including merge-folded volume matrices beyond the loaded
  translation-only decomposition (`GUI_ObjectList.cpp:3250-3256`), and
  multipart X/Y rotations, non-uniform scales and mirrors (not measured
  here).
- Affine multipart instances combined with multiple plates.
- Non-ordinary volumes and painted facets on the unsliced route,
  parametric shapes, per-part options beyond the extruder override, and
  the retained-settings `project_settings.config` refresh.
- Any sliced-route admission or parity change.

## Public verification

Generate each input at test time with live Native by round-tripping a
tracked seed whose build items carry the shapes above (no committed
Native output), plus the seeds directly. Run both executables with
`--arrange 0 --export-3mf` (no `--slice`) and compare whole archives
(3D/Objects/*.model and model_settings object records unordered, the
rest strict), in both lanes, failing-first on the final tests. The
`export_3mf`, unsliced saved, and `export_3mf_sliced` cohorts show no
pass-to-fail change against the base in either lane.
