# Adjust Dovetail depth and width

Extend the centered Dovetail cut at OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. Keep `depth` and `width` required in millimetres. Each accepts a finite value in the inclusive interval `[1, mean_size]`, where `mean_size = float((size_x + size_y + size_z) / 9.0)` from the transformed selected-solid bounds. Compute the bound from the request's selected object. Validate the original request before narrowing to the Native float representation.

Derive the tolerance upper bounds from the submitted dimensions with the existing rules `min(0.3f * dimension, 1.5 mm, 0.5f * mean_size)`. Preserve zero through those tolerance intervals. Keep the current angle intervals, centered identity frame, single-solid admission, and transactional replacement behavior.

## Geometry and admission

Use Native's `Cut::perform_with_groove` order and offsets with the submitted depth and width. The flap-width check remains `-2.f * depth / tan(flapAngle) <= width`, evaluated after the request values are narrowed as Native does. Keep the four bidirectional selected-solid groove-line intersections. A request can be within both dimension ranges and still reject when the flap width exceeds the submitted groove width. Preserve the existing diagnostic for that rejection.

The centered count-one path keeps both halves on the source plate, with the upper member placed on the cut and the lower member keeping its orientation. Preserve `_A` and `_B`, shared cut identity with checksum 2, zero connectors, live and reopened indexed geometry, and complete normalized G-code.

## Verification

Use `cut-frustum.3mf`, center `[135.5, 136, 5]` mm, inverse zoom `1/16`, 60° Flap Angle, 0° Groove Angle, and 0.1 mm tolerances. Compare the 1/4 mm control with 1.25/4, 1/3.5, 4/4, and 1/1 witnesses in official and seeded Native lanes. Every admitted witness must change both complete member streams. Include a transformed scaled-solid case whose object-derived mean-size bound rejects a request above that bound. Include the in-range 2/1 mm, 120° case as a flap-fit rejection control. Rejected requests must preserve scene and saved archive bytes.
