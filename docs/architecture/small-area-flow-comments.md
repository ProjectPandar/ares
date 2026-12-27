# Small-Area Infill Flow Compensation Comments (`GCode.cpp:10074-10080, 10136-10142, 10160-10166, 10284-10290`)

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp`:
  - `10074-10080` (linear segments, including belt `uncut_length` curve lookup with `line_length` formatting), `10136-10142` (arc-fitted linear segments), `10160-10166` (arc-fitted circular arcs), and `10284-10290` (variable-width, contoured, and sloped/scarf segments):
  - After computing `oldE = e_per_mm * length` and applying `dE = m_small_area_infill_flow_compensator->modify_flow(...)`, whenever `m_config.gcode_comments && oldE > 0 && oldE != dE`, upstream appends `Slic3r::format(" | Old Flow Value: %0.5f Length: %0.5f", oldE, line_length)` (or `arc_length`) to the extrusion feature comment.
  - For contoured (`z_contoured`) and sloped/scarf segments, `oldE` is recorded before multiplying by `extrusion_ratio` / `e_ratio`.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/extrusion.rs`:
  - Add `apply_small_area_flow` taking `(curve_length, comment_length)` and returning `(modified_e, Option<(old_e, comment_length)>)`, and `push_flow_comment` formatting `" | Old Flow Value: {old_e:.5} Length: {length:.5}"` when `Some((old_e, length))` is present (`gcode_comments && old_e > 0.0 && old_e != modified_e`), while preserving the stack-buffer fast path in `linear_segment` and `extrude_to_xyz` when no annotation is emitted.
- `crates/ares-core/src/project_slice/gcode_emit/motion/path/constant.rs`:
  - Emit the SAFC annotation on arc-fitted circular arc moves (`G2`/`G3`, `GCode.cpp:10160-10166`). Arc-fitted straight segments take their length from the scaled integer endpoints (`scaled_segment_length`, matching `GCode.cpp:10131-10132` `Line::length() * SCALING_FACTOR`).
- `crates/ares-core/src/project_slice/gcode_emit/motion/path/variable.rs`, `contour.rs`, and `motion/scarf/emit.rs`:
  - Compute `old_e` before `ratio` / `e_ratio` multiplication and forward the optional `(old_e, length)` annotation to `extrude_to_xyz` (`GCode.cpp:10078-10117, 10284-10316`).

## Included Upstream Behavior

- Exact `gcode_comments=1` SAFC comment parity across straight linear segments, arc-fitted linear and circular arc segments, variable-width paths, contoured paths, and sloped/scarf paths.
- Output with `gcode_comments=0` or unchanged flow (`oldE == dE`) remains byte-identical.

## Deferred Upstream Behavior

- The SAFC curve evaluation (`small_area.rs`) and extrusion math are unchanged. Arc-fitted straight segments now measure length from the scaled integer points (`GCode.cpp:10131-10132`) instead of unscaled floating-point endpoints, so their formatted SAFC `Length` and flow compensation use the upstream scaled length.
