# Use the leading physical layer for nominal export Z

## Upstream boundary

In OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, `src/libslic3r/GCode.cpp:2533–2547` groups nearby layer heights by `0.5 * (min + max)` and stores contributions by object index. `GCode::process_layer` instead chooses the first physical object layer, or the first support layer if there is no object layer, and reads its `print_z` (`GCode.cpp:6610–6644`). It calls `change_layer(print_z)` (`:6732`), which adds `z_offset` (`:8465`) before setting `m_nominal_z` and the writer Z (`:8483–8484`). A direct object approach passes that nominal Z to `travel_to_xyz` (`:10648–10651`). The grouping average is not the source of nominal Z.

In Ares, `crates/ares-core/src/project_slice/gcode_emit/layers/drive.inc:159–165` currently uses the merged scheduling Z for ordinary layer chunks. Use the existing `group::leading_print_z` selection (`layers/group.rs:39–54`) for those chunks; `layers/boundary.rs:44` already adds the offset at the boundary. The layer schedule remains the source for grouping, ordering and tool lookup, not for physical Z. Keep the existing belt apron and separately scheduled raft paths, and keep the current belt physical-layer selection. Do not change layer accumulation, the averaging formula, the writer's Z-band comparison, or the G-code processor. Sublayer and tower-specific Z handling are outside this slice.

## Evidence and exit criteria

The stock two-object Bambu X1C witness has two physical Z bit patterns one ULP apart at nominal `.8` and `1`. The first object's bits match Native at both heights; the rounded grouping average equals the second object's bits. Native retains the tower-exit lift and emits XY before descending at `.8`; it cancels the lift and combines XYZ at `1`. The old Ares selection reverses both outcomes. The exact inclusive comparison in `GCodeWriter::will_move_z` (`GCodeWriter.cpp:1279–1293`) is intentional: no epsilon, rounding, or post-processing tweak replaces the source value.

Require both travel shapes in the exported Native and Ares streams, and require a two-object equal-height control with matching physical Z bits to pass before and after the change. Verify with the pinned official and seeded lanes. Preserve raw artifacts and check the entire witness stream after removing only the generator line.
