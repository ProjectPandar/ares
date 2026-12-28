# Outer-Wall Volumetric Speed `f32` Narrowing Spec

## Upstream Source Boundary
- **File & function**: `OrcaSlicer/src/libslic3r/GCode.cpp:760-775` (`static float get_outer_wall_volumetric_speed(const FullPrintConfig& config, const Print& print, int filament_id, int filament_variant_idx, int extruder_id)`)
- **Call sites**:
  - `OrcaSlicer/src/libslic3r/GCode.cpp:4059-4062` (initial non-support filament placeholder insert)
  - `OrcaSlicer/src/libslic3r/GCode.cpp:11212` (per-toolchange dynamic placeholder update)

## Rust Destination Boundary
- `crates/ares-core/src/project_slice/gcode_emit/placeholders/volumetric.rs` (`outer_wall_volumetric_speed`)

## Included Upstream Behavior
Upstream computes `outer_wall_volumetric_speed` with explicit `float` (`f32`) narrowing at each step:
1. `filament_max_volumetric_speed` is narrowed to `float` (`GCode.cpp:762`).
2. `outer_wall_line_width` (or fallback `line_width` / `filament_diameter`) is narrowed to `float` before constructing `Flow(float width, float height, float nozzle_diameter)` (`GCode.cpp:764-769`).
3. `outer_wall_speed` is narrowed to `float` (`GCode.cpp:770`).
4. `outer_wall_speed * outer_wall_flow.mm3_per_mm()` is evaluated in `double` (`mm3_per_mm()` returns `double`) and narrowed back to `float` (`GCode.cpp:771`).
5. Clamping against `filament_max_volumetric_speed` happens in `float` (`GCode.cpp:772-773`), and the `float` return value (`GCode.cpp:774`) is then widened to `double` when stored in `ConfigOptionFloat` for placeholder expansion.

Without this `f32` narrowing (for example under `0.08mm Extra Fine @BBL X1C` with `layer_height = 0.08`, `outer_wall_line_width = 0.42`, `outer_wall_speed = 200`), `outer_wall_volumetric_speed` diverges by 1 ULP in `f32` and changes downstream template expressions such as `M900 K0.02 M0.0536202` vs `M0.0536201`.

## Deferred Adjacent Behavior
- Other placeholder values in `GCode.cpp` (`placeholders/` submodules) are unchanged.
- Existing `placeholders/volumetric.rs` remains the direct port of `get_outer_wall_volumetric_speed` without introducing new abstractions or compatibility shells.
