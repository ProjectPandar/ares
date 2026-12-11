# Saved layer-height profile in CLI 3MF export

## Boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), the 3MF
member `Metadata/layer_heights_profile.txt` stores each
`ModelObject::layer_height_profile` (`src/libslic3r/Format/bbs_3mf.cpp:235`).
The importer parses `object_id=<one-based ordinal>|<z>;<height>;...` records
with `atof` (`:2991-3048`) and attaches each profile to the object at its
one-based model ordinal (`:2230-2233`). The exporter writes the member from
the loaded profiles (`:7946-7979`): for every object whose profile has at
least four values and an even count, one line `object_id=%d|` followed by
`%f` values separated by `;`, and no member at all when no object qualifies.
`_save_model_to_file` calls that writer after the model and object resources
and before `Metadata/project_settings.config` (`:6690`).

Both CLI export routes share this store path. `CLI::run` calls
`CLI::export_project` for the unsliced `--export-3mf` action and for
`--slice <n> --export-3mf` (`src/OrcaSlicer.cpp:8081-8086`), and
`export_project` hands the loaded model to `store_bbs_3mf`
(`src/OrcaSlicer.cpp:8377-8405`). The GUI layer-height editing actions set
the profile on the model object (`src/slic3r/GUI/GLCanvas3D.cpp:795-848`),
so a project saved from the GUI carries this member whenever an adaptive,
smoothed or adjusted profile is present.

## Included

Admit and re-emit the stored profile on both saved-project CLI routes:
unsliced `--export-3mf` and `--slice 1 --export-3mf`.

On the Ares side the profile is already loaded onto the project objects
(`crates/ares-core/src/project/layer_height_profiles.rs`, import) and an
existing writer serializes it (`layer_height_profiles::write`). The scene
writer used by the GUI save route already emits the member through that
writer (`crates/ares-core/src/project/export.rs:255-257`). The two CLI
routes pass no scene layout, and their admission rejects the member before
writing: the unsliced route treats every member outside its known set as
unsupported (`crates/ares-core/src/project/export/saved.rs:79-100`), and the
sliced route forwards such members to the saved-assets loader, which only
admits previews, an inert cut record and auxiliary pictures
(`crates/ares-core/src/project/export/saved_assets.rs:39-84`).

This slice therefore:

- treats `Metadata/layer_heights_profile.txt` as a known member during
  saved-project admission on both CLI routes, reusing the loaded profile
  instead of copying the input member bytes;
- emits the member through the existing `layer_height_profiles::write`
  writer at the native position — after the object resources and before
  `Metadata/project_settings.config` — keeping the writer's existing rules
  (omit when no object qualifies, one-based ordinals, `%f` formatting via
  the writer's fixed-precision formatting);
- leaves the scene (GUI/web save) route unchanged: when a scene layout is
  present it remains the single emitter, so the member is never duplicated.

## Deferred

- `Metadata/layer_config_ranges.xml`, `Metadata/custom_gcode_per_layer.xml`
  and `Metadata/brim_ear_points.txt`: same admission problem, separate
  writers, separate slices.
- `--min-save` sliced export carrying the profile.
- Any change to profile import parsing, adaptive-profile generation, or
  the profiles applied while slicing.
- Multi-object and multi-plate saved projects beyond the existing
  single-object, single-plate admission of these routes.

## Public verification

Generate the saved project at test time with the Native export of the
tracked cube STL and system X1C presets (the generation the sliced-export
tests already use), then add the profile member in the shape a GUI save
writes. Run both executables with the same argv on the unsliced route
(`--arrange 0 --export-3mf`) and the sliced route (`--slice 1 --export-3mf`),
with a no-profile control generated the same way. Compare the whole
archives — every member, in order, with the existing comparator
normalization only — in both the official and seeded lanes. The control
must match without the member, and both profile cases must match with it.
