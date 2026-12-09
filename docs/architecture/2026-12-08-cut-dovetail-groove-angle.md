# Adjust the Dovetail Groove Angle

Extend the centered horizontal single-groove Cut request at OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. The existing required `grooveAngleDegrees` field accepts finite degrees in `[0, 15]` (`GLGizmoCut.cpp:2953`). Validate the supplied number before narrowing and report `Dovetail grooveAngleDegrees must be in [0, 15]` for an invalid value. Convert degrees with the same float multiply then divide as the Flap Angle control (`GLGizmoCut.cpp:2792–2857`, `Geometry.hpp:312–316`). Retain the [Flap Angle range](2026-12-08-cut-dovetail-flap-angle.md) and the depth, width, and tolerances of the [centered groove](2026-12-08-cut-dovetail-single-groove.md).

## Admission

In addition to the flap-width check, require all four lines from `GLGizmoCut.cpp:817–873,3436–3471` to hit the selected solid. Derive the preview half-length from the instance bounds radius and compute the eight endpoints in float precision before moving them from the cut frame to the solid's mesh coordinates. Check each line in both directions from its start as in `MeshUtils.cpp:492–501`. Return `Dovetail groove lines must intersect the selected solid` before cutting if a line misses. The check applies at every angle, including 0°.

## Geometry

`CutUtils.cpp:690–728` uses `Rz * Ry * Rx` (`Geometry.cpp:359–369`) for the two flap planes and their two width-clearance trims. Use `Rx` at zero, signed Flap Angle for `Ry`, and signed Groove Angle for `Rz`. Keep the centered shoulder cuts, depth-clearance trim, single-solid assembly, placement, and cut-family persistence.

## Verification

Use the centered frustum witness at `[135.5, 136, 5]` mm with inverse zoom `1/16`. At a 60° Flap Angle, compare 6° and 9° Groove Angle and the 0° control against the pinned Native probe and both Native slicer lanes. Compare live and reopened indexed mesh and placement, cut-family metadata, and complete normalized G-code for each isolated member. Retain the 45° and 120° Flap Angle controls at zero Groove Angle.

At 15° the frustum misses the second and fourth admission lines. Check that the pinned probe rejects that case before authoring and that the public Cut API returns the intersection diagnostic with the scene and saved archive intact. Check the distinct range diagnostic and the same transaction properties on either side of the interval.
