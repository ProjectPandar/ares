# Rotated and uniformly scaled instances in saved unsliced 3MF export

## Boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). The unsliced
`--export-3mf` path writes one build item per instance carrying the
instance's full matrix, with no translation-only restriction
(`src/libslic3r/Format/bbs_3mf.cpp:7422-7426`, emitted by
`_add_build_to_model_stream` at `:7869-7874`;
`ModelInstance::get_matrix()` is `m_transformation.get_matrix()`,
`src/libslic3r/Model.hpp:1139`).

The four shapes measured here are ordinary GUI states. Rotating about Z
and uniformly scaling are Object Manipulation panel states
(`change_rotation_value`, `src/slic3r/GUI/Gizmos/GizmoObjectManipulation.cpp:351`;
`change_scale_value`, `:408`), applied per instance through
`Selection::rotate` / `Selection::scale`
(`src/slic3r/GUI/Selection.cpp:1343`, `:1475`), and a duplicated instance
carries rotation and scaling (`Plater::increase_instances` copies
`get_scaling_factor()` and `get_rotation()`,
`src/slic3r/GUI/Plater.cpp:19298` at `:19315`).

Drop-to-bed leaves the saved Z offset in the state the GUI writes. For a
Z rotation, the Z extent is unchanged, so `ensure_on_bed`
(`src/libslic3r/Model.cpp:1896`; `Selection::ensure_on_bed`,
`Selection.cpp:3126`) shifts Z by `-min_z`, which is already zero for an
on-bed instance: the offset stays at its saved value. For a uniform scale
the extent grows: the measured 10 mm cube mesh spans local Z -5..5, so
at 150% it spans -7.5..7.5 and on-bed placement puts the instance offset
at Z 7.5. The scaled seeds therefore carry Z 7.5, the value the GUI
writes after scaling; the rotated seeds keep Z 5.

Ares refuses every non-translation-only instance on the unsliced route
at `crates/ares-core/src/project/export/saved/instances.rs:19`
(`!translation_only && !full_cli_slice`), exiting 243 with
`unsupported 3MF export: saved model metadata or transforms`. Prior
slices deferred exactly this route
(`cli-saved-multi-instance-unsliced-export.md`, Deferred).

## Included

- On the unsliced route, a non-translation-only instance is admitted
  under the same conditions the sliced route already applies: printable,
  `auto_drop`, and `supports_build_transform`
  (`crates/ares-core/src/project/export/saved/transform.rs`) — one loaded
  ordinary part with identity volume and source transforms, supported
  extruder options, recognized source provenance, and a finite invertible
  affine (`native_invertible_affine`). The refusal simply drops its
  unsliced-route term; no parallel predicate is added.
- The transform flows through the existing per-instance writing:
  `saved_instance` builds a full-matrix `Instance` for non-translation
  transforms and the writer serializes `instance.transform()` verbatim
  (`crates/ares-core/src/project/export/xml.rs:108-110`, the module's
  existing `transform_3mf`). Translation-only instances keep the
  existing translation-only record, so previously admitted output is
  unchanged.
- Measured shapes: single instance rotated 45 degrees about Z; single
  instance uniformly scaled to 150% at on-bed Z 7.5; two instances with
  the second rotated 30 degrees about Z; two instances with the second
  uniformly scaled to 150% at on-bed Z 7.5.

## Deferred

- Non-uniform scale, X/Y rotations, and mirrors on this route. The
  borrowed predicate's affine check is general, but this slice neither
  measures nor claims those shapes; they remain deferred.
- Multipart objects with non-translation transforms (the predicate
  admits one loaded part only), painted facets, parametric shapes, and
  the retained-settings `project_settings.config` refresh.
- Any sliced-route admission or parity change.

## Public verification

Generate each input at test time with live Native by round-tripping a
tracked seed whose build items carry the shapes above (no committed
Native output), plus the seeds directly. Run both executables with
`--arrange 0 --export-3mf` and compare whole archives (3D/Objects/*.model
and model_settings object records unordered, the rest strict), and keep
the `export_3mf` and saved unsliced cohorts green in both lanes with no
pass-to-fail change against the base.
