# Saved brim ear points in CLI 3MF export

## Boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), the 3MF
member `Metadata/brim_ear_points.txt` stores each
`ModelObject::brim_points` (`src/libslic3r/Format/bbs_3mf.cpp:241`). The
importer parses the optional `brim_points_format_version=` header (only
version 0 yields points, `src/libslic3r/Format/bbs_3mf.hpp:175`), then
`object_id=<one-based ordinal>|<x> <y> <z> <head_front_radius> ...` records
with `atof` (`bbs_3mf.cpp:3111-3181`), and attaches each list to the object
at its one-based model ordinal (`bbs_3mf.cpp:2240-2243`). The exporter
writes the member from the loaded points (`bbs_3mf.cpp:8053-8087`): for
every object with non-empty points, one line `object_id=%d|` followed by
`%f` quadruples separated by spaces, prefixed with
`brim_points_format_version=0`, and no member at all when no object
qualifies. `_save_model_to_file` calls that writer after the
layer-config-ranges writer and before `Metadata/project_settings.config`
(`bbs_3mf.cpp:6716`).

Both CLI export routes share this store path. `CLI::run` calls
`CLI::export_project` for the unsliced `--export-3mf` action and for
`--slice <n> --export-3mf` (`src/OrcaSlicer.cpp:8081-8086`), and
`export_project` hands the loaded model to `store_bbs_3mf`
(`src/OrcaSlicer.cpp:8377-8405`). The GUI brim-ears gizmo sets the points
on the model object (`src/slic3r/GUI/Gizmos/GLGizmoBrimEars.cpp:867-872`),
so a project saved from the GUI carries this member whenever painted ears
are present, and `Brim.cpp:395-428 make_brim_ears` consumes them when
slicing.

## Included

Admit and re-emit the stored points on both saved-project CLI routes:
unsliced `--export-3mf` and `--slice 1 --export-3mf`.

On the Ares side the points are already loaded onto the project objects
(`crates/ares-core/src/project/brim_ear_points.rs`, import) and consumed
by the brim-ears slicing path. There is no writer yet, and the scene
writer refuses the points (`crates/ares-core/src/project/export/scene.rs`
`unsupported("brim ear points")`). The two CLI routes pass no scene
layout, and their admission rejects the member before writing: the
unsliced route treats every member outside its known set as unsupported
(`crates/ares-core/src/project/export/saved.rs:79-100`), and the sliced
route forwards such members to the saved-assets loader, which only admits
previews, an inert cut record and auxiliary pictures
(`crates/ares-core/src/project/export/saved_assets.rs:41-84`).

This slice therefore:

- treats `Metadata/brim_ear_points.txt` as a known member during
  saved-project admission on both CLI routes, reusing the loaded points
  instead of copying the input member bytes;
- adds a writer mirroring `bbs_3mf.cpp:8053-8087` — omit when every
  object is empty, the `brim_points_format_version=0` header, `%f`
  quadruples (position then head-front radius), one-based model ordinals
  in model order;
- emits the member at the native position — after the object resources
  (and after the layer-height profile member), before
  `Metadata/project_settings.config` — keeping member order, since the
  archive comparator is order-sensitive;
- leaves the scene (GUI/web save) route refusal unchanged.

## Deferred

- `Metadata/layer_config_ranges.xml` and
  `Metadata/custom_gcode_per_layer.xml`: same admission problem, separate
  writers, separate slices.
- `--min-save` sliced export carrying the points.
- Lifting the scene-route refusal for non-empty points.
- Any change to brim-ear import parsing or painted-ear slicing behaviour.
- Multi-object archives on the unsliced route: the saved unsliced export
  admits one saved object only, independent of this member; the sliced
  route covers the ordinal mapping.

## Public verification

Generate the saved project at test time with the Native export of the
tracked cube STL and system X1C presets (the generation the sliced-export
tests already use), then add the brim member in the shape a GUI save
writes. Run both executables with the same argv on the unsliced route
(`--arrange 0 --export-3mf`) and the sliced route (`--slice 1 --export-3mf`),
with a no-member control generated the same way. Compare whole archives:
the unsliced route member-by-member in order, the sliced route with the
existing sliced comparator (members compared with the object-model and
plate-G-code spans sorted as upstream writes them in parallel;
`plate_1.gcode` included). Also cover a two-object archive on the sliced
route (built with the existing multi-object helper) carrying points on
the second object only, so the ordinal mapping skips the empty first
object. All cases run in both the official and seeded lanes.
