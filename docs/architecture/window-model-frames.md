# Window model frames

Status: TODO 672 frame correction. Target upstream: OrcaSlicer v2.5.5
(`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).

## Source boundary

- `Plater::priv::load_files` (`Plater.cpp:9879-9884`) calls
  `obj->rotate(preferred_orientation, Z)` only in the non-3MF branch
  (`read_from_file`: STL/OBJ/AMF/DRC). `center_around_origin(false)` at
  `:10005` is guarded by `!type_3mf && !type_any_amf`; a loaded 3MF project
  keeps its stored volume and instance matrices and zero `origin_translation`.
- A 3MF project/geometry load only grounds instances:
  `ensure_on_bed(is_project_file)` (`:10018-10019`; `is_project_file` is true
  for a project archive and false for geometry import). `ensure_on_bed` uses
  `ModelObject::update_min_max_z` (row-Z dot vertex, Z translation added once)
  and the float `SINKING_Z_THRESHOLD` / `SINKING_MIN_Z_THRESHOLD` constants
  (`plater::selection`); `allow_negative_z` is true for a project file and
  false for geometry import. It translates every instance of an auto-drop
  object and leaves `origin_translation` unchanged.
- Non-3MF model files (STL/OLTP/OBJ/AMF/DRC) use the original `read_from_file`
  frame: rotation by `preferred_orientation` with centring, unit conversion,
  multipart merge, `center_around_origin(false)` for non-AMF, and one instance
  for objects without instances (TODO 625 slice A `finish_model_file`). The
  `ModelObject::center_around_origin` shift (`Model.cpp:1896-1907`) is added
  to `origin_translation`; where the original resets `origin_translation`
  (e.g. scale-down, assemble, split) it stays zero. STEP load centres the same
  way (`volume = T(shift)*V`, `instance = I*T(-shift)`,
  `origin_translation = shift`) and grounds through `ensure_on_bed(false)`.
- There is no deferred window state: `window_volume_translation`,
  `window_instance_translation`, `window_*_transform` and
  `materialize_window_frame(s)` are removed. Every reader (view, slice, save,
  edits, exports) uses the stored matrices; `origin_translation` is only the
  native object field used by the STL export branches that subtract it.
- Exported 3MF volume matrices are the stored matrices (with the original's
  Euler-angle/scale rebuild where the original mutates them via
  `plater::transformation::{rotation, with_rotation, scaling_factor, mirror,
  with_mirror, without_offset}`); the special `-0` `component_transform_3mf`
  rule is gone and components print through `transform_3mf` 9 digits.

## Verification

`crates/ares-core/tests/window_frames.rs` runs the Lead's coordinate cases:
off-centre STL meshes x {loaded, moved, rotated Z, rotated X, scaled, mirrored}
and 3MF fixtures with off-centre/rotated/mirrored volumes; every scene world
bounding box must equal the exported STL bounding box. The STL and Generic 3MF
native probes compare the exported files against the original's code on the
same fixtures (both official and seeded lanes).
