# Writer travel at a same-tool sequential handoff

Port the writer dispatch for the same-tool handoff in OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). The handoff takes place after the outgoing object's last layer and before the incoming object's first layer in a by-object print without a wipe tower.

## Upstream behavior

1. Set the next object's origin, retract with the default `NormalLift`, request Z at `m_max_layer_z + z_hop`, and travel to local `(0, 0)`. The clearance Z request uses `travel_to_z` with its default `force = false`. See `src/libslic3r/GCode.cpp:4664–4693`, `src/libslic3r/GCode.hpp:309`, and `src/libslic3r/GCodeWriter.hpp:103`.
2. Retraction feeds the writer's lazy-lift state. The writer checks the filament's lift band, current lift, and deferred lift before scheduling a positive target lift. For the subsequent clearance Z request, `will_move_z` determines whether to emit a Z move or adjust the lift relative to the requested nominal Z. See `src/libslic3r/GCode.cpp:10865–10895` and `src/libslic3r/GCodeWriter.cpp:901–931,1156–1173,1279–1294`.
3. For the direct origin move, `GCode::travel_to` passes the writer-frame destination, nominal Z, and layer-change force flag to `travel_to_xyz`. The writer consumes a deferred lift first. With no deferred lift and no required Z move, it adjusts the lift state and calls `travel_to_xy`. A required or forced Z move uses the XYZ path. See `src/libslic3r/GCode.cpp:10634–10651` and `src/libslic3r/GCodeWriter.cpp:980–1011,1092–1140`.

## Rust boundary

Update `same_tool_origin_travel` in `crates/ares-core/src/project_slice/gcode_emit/layers/transition.rs`. Feed its existing retract and lift state into `motion::tower::writer_z` with a non-forced clearance request. Reuse the writer travel continuation used by `motion::origin::travel_to_changed_tool_origin` in `crates/ares-core/src/project_slice/gcode_emit/motion/origin.rs` for the origin move. The continuation decides whether to emit XY or XYZ from the nominal Z, live writer Z, deferred lift, and force state. That dispatch applies at every hop height, including zero. Use the existing writer-frame XY offset and retain the ordering of travel acceleration, retraction and lift, object labels, and writer motion.

The same-tool transition owns this dispatch. Tool selection and template execution, perimeter routing, and skirt and brim emission belong to their existing upstream boundaries.

## Witness and controls

Derive two checked-in Kobra 3 projects from `tests/parity/validation/sequential-clearance/shared-volume-above.3mf`. The two cubes print sequentially with the same tool. The projects differ only in the `z_hop` setting.

| Case | `z_hop` | Whole-stream contract |
| --- | --- | --- |
| Zero-hop witness | `["0"]` | The baseline emits `G1 Z9.96 F21000` and then includes `Z9.96` on its origin move. Native emits `G1 X20 Y20 F21000` for the handoff. Require the baseline mismatch and full Native parity after the fix. |
| Stock-hop control | `["0.4"]` | Require full Native parity before and after the fix. |

Run Native first under both `parity-official` and `parity-seeded`. Compare the complete streams with `compare_ordered_bytes_generator_only`, retaining timing, configuration, and the tail. Run all seven existing `cli_sequential_clearance` cases and the three `no_move_z_lift` cases covering J1 same-tool by-object, changed-tool by-object, and two-tool by-layer travel in both profiles.
