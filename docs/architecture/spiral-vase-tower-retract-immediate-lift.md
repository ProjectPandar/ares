# Spiral-vase tower finish-first retract uses the immediate lazy-lift branch

Upstream `WipeTowerIntegration::append_tcr` (`GCode.cpp:1151-1157`) performs
its finish-first retract with `gcodegen.retract()` before traveling to the
tower start. `GCode::retract` (`GCode.cpp:10838-10898`) calls
`m_writer.lazy_lift(lift_type, m_spiral_vase != nullptr)` at `:10890-10894`.
In `GCodeWriter::lazy_lift` (`GCodeWriter.cpp:901-932`), the spiral-vase
branch (`:917-925`) sets `m_lifted = target_lift` and immediately emits
`_travel_to_z(m_pos(2) + target_lift, "lift Z")`; it never stores
`m_to_lift`. Only the non-spiral branch leaves a deferred hop for a later
travel to consume.

Ares routed `append_tcr`'s finish-first retract through
`wipe_tower/type1/emit.rs:60-62` and `motion/tower.rs::retract`. That helper
emitted `retract_and_wipe` and then unconditionally called
`travel::schedule_normal`, which stored a pending normal lift even when
`state.spiral_vase` was true. The tower travel's acceleration `M204` and XY
move then consumed the deferred lift, producing `M204` before the lift and
an extra `G1 Z` at the travel instead of the immediate spiral lift before
`M204`. `motion/tower.rs::change_layer` made the same unconditional deferral
for its layer-change retract, while `GCode::change_layer` (`GCode.cpp:8466-8469`)
also passes the spiral-vase flag through the same `lazy_lift` branch.

The repair branches `motion/tower.rs::retract` and `::change_layer` on
`state.spiral_vase`: spiral vase calls `append_spiral_vase` immediately after
the retract (before acceleration/travel), while ordinary/non-spiral retracts
keep `schedule_normal` and `defer_layer_change_lift`.
