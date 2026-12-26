# Negative Object/Part `wall_loops` and `bottom_shell_layers` Overrides

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:12465,12473` (`Slic3r::validate(const FullPrintConfig&, bool)`): checks `wall_loops < 0` and `bottom_shell_layers < 0` on the global `FullPrintConfig`, not on object/part `Metadata/model_settings.config` overrides.
- `OrcaSlicer/src/libslic3r/LayerRegion.cpp:119-122` (`LayerRegion::make_perimeters`), `OrcaSlicer/src/libslic3r/PrintObject.cpp:1952,2521` (`detect_surfaces_type`, `discover_vertical_shells`), and `OrcaSlicer/src/libslic3r/GCode.cpp:6662`: cast `bottom_shell_layers.value` (`int`) to `size_t` when comparing against `layer.id()` / `m_layers.size()` for `spiral_mode` bounds, and `OrcaSlicer/src/libslic3r/Layer.cpp:148` / `PerimeterGenerator.cpp:628-630` test `> 0`.
- `OrcaSlicer/src/libslic3r/PerimeterGenerator.cpp:1545,2703,2739` and `OrcaSlicer/src/libslic3r/Arachne/WallToolPaths.cpp:90,535`:
  - `process_classic()` computes signed `int loop_number = wall_loops + extra_perimeters - 1` and emits zero loops when `loop_number < 0`.
  - `process_arachne()` passes `size_t(coord_t(loop_number + 1))` as `inset_count`, and `WallToolPaths::generate()` clamps `max_bead_count = (inset_count < std::numeric_limits<coord_t>::max() / 2) ? 2 * inset_count : std::numeric_limits<coord_t>::max()`.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/perimeters/context.rs`: replace panicking `usize::try_from(region_options.bottom_shell_layers.0).expect(...)` with C++ `size_t` cast semantics (`region_options.bottom_shell_layers.0 as usize`).
- `crates/ares-core/src/project_slice/prepare_infill/surface_type_detection/stage.rs`, `crates/ares-core/src/project_slice/gcode_emit/spiral_vase.rs`, `crates/ares-core/src/project_slice/slicing_mode_intersections.rs`: apply the same C++ `size_t` cast semantics for `bottom_shell_layers`.
- `crates/ares-core/src/project_slice/perimeters/classic/top_split/config.rs`: remove the extra `region.wall_loops.0 < 0` rejection so signed negative overrides follow `process_classic()`.
- `crates/ares-core/src/project_slice/perimeters/arachne/walls.rs` and `crates/ares-core/src/arachne/wall_toolpaths.rs`: pass `(loop_number + 1) as usize` and clamp `max_bead_count` against `i32::MAX / 2` like `WallToolPaths.cpp:535`.

## Included and Deferred Behavior

- **Included**: negative `bottom_shell_layers` and `wall_loops` overrides in object/part `Metadata/model_settings.config` on Classic and Arachne slicing routes, matching Native exit code, `result.json`, and G-code output without panicking.
- **Deferred**: global `project_settings.config` negative `wall_loops` / `bottom_shell_layers` validation remains rejected by `Slic3r::validate` (`rc=238`); negative `wall_loops` in `Metadata/layer_config_ranges.xml` crashes Native with `SIGSEGV` (`-11`) and remains outside scope.
