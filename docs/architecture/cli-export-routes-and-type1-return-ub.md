# CLI Export Routes (BBL Plain Arrange, Mixed STL+3MF 3MF Export, Timelapse) and Type1 Return UB

## Scope

Source-cited slice of `OrcaSlicer@40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` covering:

1. **BBL plain 3MF explicit `--arrange 1` on `--export-3mf`**
   - Upstream: `src/OrcaSlicer.cpp:1767,5051-5066` (`is_bbl_3mf` clears default `need_arrange = false`, while explicit `--arrange 1` sets `need_arrange = true` regardless of `is_bbl_3mf`).
   - Ares destination: `crates/ares-core/src/project/export/geometry/load.rs` (`PlainLoadOptions::arrange_forced`), `crates/ares-core/src/project/export/saved_presets.rs`, and `crates/ares-core/src/project/export/geometry/load/build.rs`.
   - Included: honor `--arrange 1` on BBL-family plain 3MFs during unsliced `--export-3mf`, while preserving `--arrange 0` and default unarranged placement for BBL-family plain 3MFs.

2. **Mixed STL + 3MF positional lists on unsliced `--export-3mf`**
   - Upstream: `src/OrcaSlicer.cpp:1728-1990` (load all positional inputs into `m_models`, rejecting BBL 3MFs after position 0 at `:1759-1765`), `:4040-4055` (merge `m_models` into one `Model`), `:5051-5066,5619-6093` (default arrange when last input is non-BBL unless `--arrange 0`), `:8375-8405` (`store_bbs_3mf`).
   - Ares destination: `crates/ares-cli/src/export_3mf/route.rs`, `crates/ares-core/src/project/export/saved_presets.rs`, `crates/ares-core/src/project/export/geometry/many.rs`, and `crates/ares-core/src/project/export/geometry/load/build.rs`.
   - Included: mixed `.stl` + plain `.3mf` (in either order) and saved `.3mf` + `.stl` on unsliced `--export-3mf` (auto, `--arrange 0`, `--arrange 1`), preserving STL `source_offset` and saved-first plate/settings/instance identity, plus rejecting trailing BBL 3MFs (`FileListInvalidOrder`, exit `252`).

3. **`--enable-timelapse` forwarding and `slice_info` `timelapse_type` on `--export-3mf`**
   - Upstream: `src/OrcaSlicer.cpp:1593-1595,2532-2533,4305-4320` (`enable_timelapse` + `timelapse_type == tlSmooth` keeps `enable_prime_tower` active after single-filament preset mapping) and `src/libslic3r/Format/bbs_3mf.cpp:8742-8746` (`slice_info.config` `timelapse_type` metadata starts from `config.opt_enum<TimelapseType>("timelapse_type")`, overridden to `-1` only on `NOT_GENERATE_TIMELAPSE`).
   - Ares destination: `crates/ares-cli/src/export_3mf.rs`, `crates/ares-cli/src/export_3mf/stl.rs`, `crates/ares-core/src/project/export/saved_presets.rs`, `crates/ares-core/src/profiles/load_settings/project.rs`, `crates/ares-core/src/gcode_processor.rs`, `crates/ares-core/src/project_slice/gcode_emit/archive.rs`, and `crates/ares-core/src/project/export/xml/slice_info.rs`.
   - Included: forward `args.enable_timelapse` onto `CliUnsliced3mf` (`project_for_3mf_export` / `SelectedProfile.enable_timelapse`) and onto `SlicerContext` in `export_3mf::stl::export_stl`, and emit the configured `timelapse_type` enum value in `Metadata/slice_info.config`.

4. **`--uptodate --slice 2` on `print-bed-two-plates.3mf` (Upstream UB)**
   - Upstream: `src/libslic3r/GCode.cpp:1521-1538` default-constructs `Vec3f gcode_last_pos` (uninitialized Eigen storage) before calling `GCodeProcessor::get_last_position_from_gcode` (`GCodeProcessor.cpp:4331-4385`). Because X2D `change_filament_gcode` emits `G1 Y256 F18000` without an `X` axis, `gcode_last_pos.x()` reads uninitialized stack bytes in Native, causing nondeterministic Type 1 tower-entry travel (`Y227.647` vs `Y232.859`) and downstream `M73` shifts between Native builds (`official` vs `seeded`).
   - Ares destination: no production code change; `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/travel.rs:15` deterministically initializes `start = [0.0_f32; 3]`, matching `seeded` Native byte-for-byte across all 337,634 lines. Covered by a deterministic parity test that initializes `X` in `change_filament_gcode` so both lanes agree byte-for-byte.

## Deferred

- Multi-plate saved `--slice 0 --export-3mf --outputdir` loose G-code naming (`export_3mf/saved.rs`, `export/sliced/selection.rs`) and `--slice 0 --export-3mf` on BBL plain / multi-object plain / multi-input lists (`export_3mf/plain.rs`, `export/sliced/member.rs`) are deferred to avoid overlapping with concurrent sliced-3MF export work.
