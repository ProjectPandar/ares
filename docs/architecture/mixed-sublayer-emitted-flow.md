# Mixed-Sublayer Flow at Every Extrusion Emission Site

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:9489` (`GCode::_mm3_per_mm`): a scarf sloped path multiplies its flow by `scarf_joint_flow_ratio`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:9521-9524` (`GCode::extrude`): every emitted extrusion multiplies `_mm3_per_mm` by `m_sub_layer_flow_ratio` and uses `m_sub_layer_height` when a mixed-color sublayer is active.
- `OrcaSlicer/src/libslic3r/GCode.cpp:10060-10114` (`GCode::extrude_path` / sloped-path emission): the same mixed-sublayer ratio applies to sloped XYZ emission and to variable-speed processed points, not only constant-speed linear segments.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/extrusion.rs` owns the single emission flow helper `effective_flow_at_emission`: print, filament, feature/slope, first-layer, brim, and mixed-sublayer ratios in one place. The raw `effective_flow` helper is merged into it.
- `motion/scarf/emit.rs` (sloped scarf segments), `motion/path/variable.rs` (overhang-speed processed sloped segments), and `motion/path/contour.rs` (Z-contoured `ZKind::Contoured` segments) call `effective_flow_at_emission` like the ordinary linear/processed/planar paths.

## Included and Deferred Upstream Behavior

- **Included**: mixed-sublayer `flow` ratio on scarf, variable-speed slope, and Z-contoured emission paths; all other flow factors remain unchanged.
- **Deferred**: no change to mixed-sublayer geometry or slicing; only flow at emission is aligned.

## Compatibility Shell Status

The three sloped/Z-contoured call sites previously used the raw `effective_flow` helper that omitted `state.mixed_sublayer.flow`. They now share `effective_flow_at_emission`, and `effective_flow` is merged into that helper.
