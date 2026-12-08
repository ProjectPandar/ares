# Adjust the Dovetail Flap Angle

This extends [one centered dovetail groove](2026-12-08-cut-dovetail-single-groove.md) at OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. `GLGizmoCut.cpp:2952` exposes Flap Angle from 30° through 120°. `GLGizmoCut.cpp:2792–2857` converts the edited float degrees with `Geometry.hpp:312–316` (`deg2rad<float>`).

## Request and admission

The public Cut request still requires `groove.flapAngleDegrees`. Accept finite supplied degrees in **[30, 120]**, checking the original number before converting it to float and then radians (`float(PI) * float(degrees) / 180.f`). Reject an out-of-range value with a diagnostic naming `flapAngleDegrees` and both bounds. The headless API rejects raw requests rather than clamping them like the GUI slider. Keep the other five required values from the centered groove and retain the same frame, solids, placement and output restrictions.

Apply the flap-width gate from `GLGizmoCut3D::has_valid_groove` (`GLGizmoCut.cpp:3436–3443`): reject if `-2.f * depth / tan(flaps_angle) > width`, using the converted float angle. Make the range and width checks before cutting. With the retained depth of 1 mm and width of 4 mm, this gate does not exclude any angle in the slider interval. It must still precede the geometry; do not widen depth or width to make a rejection witness. Like the fixed-angle cut, subcuts that cannot form the requested solids fail before installing replacements.

## Geometry

Use the converted angle for `h_side_shift`, the two local-Y flap plane rotations, and both width-clearance trim rotations in `CutUtils.cpp:690–731`. The shoulders, depth-clearance trim, merge order, placement and cut-family metadata are unchanged. The production boundary remains `crates/ares-core/src/plater/cut/groove.rs` for request checks and `crates/ares-core/src/project/domain/cut/groove.rs` for the subcuts, with the existing WASM route and a numeric `CutGroove.flapAngleDegrees` in `web/packages/ares-wasm-js/src/publicExports.ts`.

This slice ports the flap-width gate but not the selected-solid probe lines from `has_valid_groove`. Groove Angle, off-center frames, multiple grooves, Depth, Width and tolerance edits are also outside the slice.

## Verification

Keep the frustum witness and frame `[135.5, 136, 5]` mm from the centered-groove spec. Use 60° as the unchanged control, 45° as the acute adjustment, and 120° as the inclusive upper bound with a negative tangent. Both adjustments are admitted with four line hits by the pinned headless adapter. In the official and seeded lanes, each changes both complete normalized Native member streams compared with 60°.

For each angle, compare Ares live and saved/reopened geometry and placement with Native, check the shared cut family, then compare both isolated halves' complete normalized G-code with both Native lanes after their readback. Reject supplied values immediately outside both bounds, including values that would round to a valid boundary in float, with unchanged scene and saved archive. Keep the existing rejections for the other five fixed fields.
