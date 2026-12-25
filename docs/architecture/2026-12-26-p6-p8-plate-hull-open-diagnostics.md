# P6 & P8 Slice-All Plate Volume, Empty-Plate Arrange, Convex-Hull Export, and Open-Error Diagnostics

## Scope and Upstream Sources

This specification covers the source-cited Rust rewrite slices for `libslic3r` / `OrcaSlicer` CLI behavior across four disjoint parity clusters (P6 and P8), plus explicit non-port deferrals for upstream C++ undefined behavior and headless-only GLFW thumbnail logs.

### 1. P6-2 — All-Plates Slicing Volume Gate (`--slice 0`)
- **Upstream:**
  - `OrcaSlicer/src/OrcaSlicer.cpp:1758` (`Model::read_from_file(..., plate_to_slice)`): when `plate_to_slice == 0`, the importer loads all objects and instances across every plate; only positive `plate_to_slice` filters imported objects by `<plate>` membership (`OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2215-2221`).
  - `OrcaSlicer/src/OrcaSlicer.cpp:6547-6560` (`model.update_print_volume_state(build_volume)`): for every plate in the `--slice 0` loop, every loaded `ModelInstance` is classified geometrically against `part_plate->get_shape()`. An instance listed under `<plate>` 1 in `Metadata/model_settings.config` whose world transform places it physically on Plate 2 (e.g. `saved-many-plates/across-plate-border.3mf`) is therefore `ModelInstancePVS_Inside` on Plate 2 (`triangle_count = 80`) and outside Plate 1, while `--slice 2` (`plate_to_slice = 2`) only imports `<plate>` 2's objects (`triangle_count = 60`).
- **Rust destination:**
  - `crates/ares-core/src/project/domain/plate_selection.rs` (`Project::plate_view_for_slice_all` / `plate_view`) and `crates/ares-core/src/project_slice/cli_plates.rs` (`prepare_plates`).
  - Preserves `--slice N` (`selected_import = true`) and library `Project::select_plate` behavior while letting `--slice 0` pass all loaded instances to `update_print_volume_state`.
- **Included guard (P6-1):**
  - `saved-many-plates/overhang.3mf` (`--slice 0 --export-3mf`) is covered by the plate-origin `AutoLift::prepare` shift fix (`Print.cpp:890,7135-7140`) and guarded in `crates/ares-cli/tests/orca_parity/export_3mf_sliced/selection/many_plates.rs`.

### 2. P8c — Empty-Plate Initialization Before CLI Saved-Project Arrange (`--export-3mf`)
- **Upstream:**
  - `OrcaSlicer/src/slic3r/GUI/PartPlate.cpp` (`PartPlateList::init`, `PartPlateList::compute_origin_for_unprintable` `:6037-6043`): `PartPlateList` always has Plate 1 initialized before `reload_all_objects` and arrangement. A plain/plate-less 3MF with `<object>` metadata and zero `<plate>` elements (e.g. `two-loaded-filament-arrange/plain-extruder2.3mf`) still initializes Plate 1 before arranging.
- **Rust destination:**
  - `crates/ares-core/src/plater/arrange_job/cli.rs` (`arrange_cli_all_impl`): call `crate::plater::initialize_slice_plates(project)` before `PlaterSession::with_project`.
  - `crates/ares-core/src/plater/plate_list.rs` (`PlateList::origin_for_unprintable`): guard `self.cols == 0` so unsigned subtraction `max_count + self.cols - 1` can never underflow/wrap.

### 3. P8a — Convex-Hull Bounding Box and Failed-Hull Diagnostics
- **Upstream:**
  - `OrcaSlicer/src/libslic3r/Model.cpp:1803-1813` (`ModelObject::instance_convex_hull_bounding_box`), `Model.cpp:2811-2815,2904-2907` (`ModelVolume::calculate_convex_hull` / `get_convex_hull`), `Model.cpp:3117-3125` (`scale_geometry_after_creation`), and `OrcaSlicer/src/libslic3r/TriangleMesh.cpp:517,1358-1382` (`its_convex_hull`).
  - When 3D convex hull construction fails on a planar/degenerate mesh, `its_convex_hull` logs `its_convex_hull: Unable to create convex hull` (`BOOST_LOG_TRIVIAL(error)`) and returns an empty `TriangleMesh`. `instance_convex_hull_bounding_box` therefore yields an undefined/empty bounding box so `PartPlate::intersect_instance` (`PartPlate.cpp:4619-4638`) does not assign that instance to any plate (omitting `<model_instance>` from `<plate>` in `Metadata/model_settings.config`, as in `planar-cut/split-flat-two-sheets.3mf`).
- **Rust destination:**
  - `crates/ares-core/src/project/export/saved_presets/plates.rs` (`instance_bbox` / `assign_geometric`): derive the model-space box from `volume.mesh().convex_hull_vertices()` and skip plate assignment when no model-part hull vertex exists.
  - `crates/ares-cli/src/diagnostics.rs` + `crates/ares-cli/src/first_3mf.rs` (`admit_direct`): inspect loaded project volumes externally via `volume.mesh().convex_hull_vertices().is_none()` (without modifying `crates/ares-core/src/project/domain/mesh.rs`) and record `its_convex_hull: Unable to create convex hull` on `00000.log` for each failed hull computation (`1` for a single-volume planar mesh, `2` when load + transform recomputation retries an empty hull per `Model.cpp:3120-3122`).

### 4. P8b — First-3MF Open and Embedded-Settings Parse Diagnostics (`00000.log`)
- **Upstream:**
  - `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:1843`: failed archive open records `Unable to open the file<path>` (`first-3mf-open-errors/garbage.3mf`).
  - `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2806-2810` + `Config.cpp` (`load_from_json`): malformed `Metadata/project_settings.config` JSON records `load_from_json: parse ... got a nlohmann::detail::parse_error, reason = ...` and `Error load config from json:JsonParseError: ...` (`first-3mf-open-errors/bad_json.3mf`).
- **Rust destination:**
  - `crates/ares-cli/src/first_3mf.rs` (`admit_direct`, `admit_first`) and `crates/ares-cli/src/diagnostics.rs` (reusing existing `DiagnosticLog::embedded_settings_parse_error` and adding `cannot_open_file`), keeping `slice_plates.rs` and `export_3mf/saved.rs` untouched.

## Deferred / Non-Port Upstream Behavior

1. **Uninitialized `BBoxData` fields on `wipe_tower` (`validation/print-bed-multi-used.3mf`):** `OrcaSlicer/src/libslic3r/GCode/ThumbnailData.hpp:49-58` leaves `float area;` and `float layer_height;` uninitialized, and `OrcaSlicer/src/OrcaSlicer.cpp:8028-8040` only sets `name`, `id`, and `bbox`. Native reads reused stack values from the previous object loop iteration (C++ UB). Ares keeps deterministic `0.0` in `crates/ares-core/src/project/export/xml/plate.rs`.
2. **Uninitialized `Vec3f gcode_last_pos` tower-return X (`validation/print-bed-multi-used.3mf`):** Already classified in `docs/architecture/2026-10-30-tower-return-travel-uninitialized-read.md` (`GCode.cpp:1520-1522`). Not emulated.
3. **Out-of-bounds `new_nozzle_volume_type[e_index]` read (`planar-cut/split-flat-two-sheets.3mf`):** `OrcaSlicer/src/OrcaSlicer.cpp:3421-3437` resizes `new_nozzle_volume_type` to `m_extra_config`'s 1-element vector, then indexes `e_index = 0..4` on a 4-extruder machine, logging heap garbage (`unsupported NozzleVolumeType=21840`). C++ UB; not emulated.
4. **Internal libqhull `stderr` warnings (`arrange-hull/{duplicate-minimal,duplicate-original,mirror-minimal}.3mf`):** `QH7089`/`QH7085` stderr messages come from C `libqhull` internals (`~Qhull()`); Ares uses a pure-Rust quickhull and does not emulate C-library stderr noise.
5. **Non-deterministic `<object>` element order in `Metadata/model_settings.config`:** `bbs_3mf.cpp:6218,8306` iterates `std::map<ModelObject const *, ObjectData>` ordered by heap pointer address.
6. **Lazy `00000.log` creation on clean unsliced `--export-3mf` (P8d: `cli-arrange-copies/fa-n2sup.3mf`, `type1-petg-switcher/*`):** Headless Native writes only GLFW/OpenGL thumbnail errors to `00000.log`, which strip to empty text under GLFW-filtering comparators. Ares retains lazy `00000.log` creation (no empty log file emitted when zero non-GLFW diagnostics occur).
