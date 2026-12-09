# Adjust Dovetail depth and width tolerances

Extend the [centered Dovetail cut](2026-12-08-cut-dovetail-single-groove.md) at OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. Keep `depthTolerance` and `widthTolerance` required, in millimetres. Each accepts a finite value in `[0, maximum]`, where `maximum = min(0.3f * dimension, 1.5f, 0.5f * mean_size)` (`GLGizmoCut.cpp:629–670,2671–2686,2950–2951`). Use the corresponding requested depth or width and `mean_size = float((size_x + size_y + size_z) / 9.0)` from the transformed selected-solid bounds. Resolve the maximum in float precision and compare the supplied number with that maximum before narrowing. Do not derive any value from camera state.

Reject invalid values naming the field and its bounds before replacing any object. Keep the current depth, width, Flap Angle and Groove Angle rules, centered horizontal frame, and four-line admission check.

## Geometry

`CutUtils.cpp:711–731` uses the two float tolerances promoted to double. Set the lower depth trim at `-half_depth + depth_tolerance` and shift each side trim inward by `0.5 * width_tolerance`. These trims contribute only the retained side. Follow Native's behavior when a zero-tolerance trim coincides with a previous cut: keep the selected side even if the other is empty, preserving Native's treatment of coplanar facets. Do not skip zero trims or repair their output. The shoulder and flap cuts still require the pieces they contribute. Preserve placement and cut-family metadata.

## Verification

Use the 60° Flap Angle, 0° Groove Angle, depth 1 mm and width 4 mm centered frustum. The 0.10/0.10 mm control, depth and width maxima (nominally 0.30 and 1.20 mm), both maxima together, and each zero tolerance must match the pinned Native cut, live and reopened geometry, placement, and cut-family metadata. Compare each successful isolated member's whole normalized G-code with both Native lanes. The width-zero frustum upper member is authored and reopens, but slicing fails with an empty first layer. Check this separately from the successful lower stream. Reject negative and above-maximum values without changing the scene or saved archive.
