# Mixed-sublayer object-end label boundary

Port the object-end label placement in OrcaSlicer v2.5.0 `src/libslic3r/GCode.cpp` on Ares `62a1647a2d4f4b49c9c88095bdd0602af7bff800`. At Native pin `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, lines 7817–7849 iterate the mixed groups for the current physical tool. Lines 8100–8117 queue an end label for each printed instance. A subsequent instance can consume the pending label via the ordinary object transition, including the writer call at line 9404. The explicit flush at lines 8123–8129 follows the mixed-group loop, so the last pending label reaches the output before the next physical tool pass.

In `crates/ares-core/src/project_slice/gcode_emit/layers/`, `InstanceTour::append_sublayer` in `island_visits.rs` currently marks every group's final entry. `tool_buckets.rs` appends the entries of each group to the same physical-tool tour. Replace the per-group marker with the end of the combined mixed entries for that tool, using the existing `tool_entry.rs` flush and nominal Z handling. The scope is label placement for towerless by-layer fixed mixes with finite positive ratios. Component scheduling, Z and flow calculations, curves, supports, and validation are deferred. The undefined behavior for nonfinite ratios at `ToolOrdering.cpp:2242` and `:2723` is excluded.

Expect an assembly conflict where `a618d7eb8` and `60abd4b7f` introduce or carry the per-group marker. Preserve the accepted mixed-instance order on `62a1647a2` when reconciling `island_visits.rs`.

## CLI parity

Use the two-object X1C premise with 0.20 mm and 0.16 mm layer grids. Both configured mixtures use the same two physical tools with finite positive ratios. The active two-slot witness must show that at nominal Z 1.0 on T0, the next object's comment and wipe precede the preceding object's `M625`. The control keeps both configured mixtures and assigns both objects to one slot.

Commit the CLI witnesses before implementation. Require the two-slot case to fail on the witnessed `M625` placement and the control to pass in both official and seeded lanes. Compare the complete ordered G-code with only generator metadata normalized. After the fix, require focused parity and a paired broad run of mixed-filament and object-label cases against `62a1647a2` with no pass-to-fail transitions.
