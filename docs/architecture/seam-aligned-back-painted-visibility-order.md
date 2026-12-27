# aligned_back visibility bias order with painted regions

`raycast_visibility` (`OrcaSlicer/src/libslic3r/GCode/SeamPlacer.cpp:165-217`)
initializes each global visibility sample to `1.0f`, immediately adds the
`spAlignedBack` front-bias adjustment
`clamp((normal.dot(Vec3f(0, -1, 0)) + 1.2f) * 0.5f, 0.0f, 1.0f)` when the
configured seam position is `aligned_back`, and then subtracts
`decrease_step` for every blocked ray. The f32 rounding of that recurrence
depends on adding the bias before the decrements.

Ares `project_slice/seam_placement/visibility.rs` adds the bias after the
ray loop in the non-negative branch (`adjust_visibility`), while its
negative-volume branch already starts from `1.0 + front_bias`. With painted
colour splitting an object into several perimeter regions, several seam
candidates in the same layer have equal or near-equal visibility; the
different rounding flips their comparator order on
`support_cubic` (`c0070`, paint_color split2, `seam_position=aligned_back`),
moving the seam and changing the G-code from layer Z 3.82 onward. The same
object with a single region, or with other seam positions, is unaffected.

The non-negative branch must add the front bias before the ray decrements,
matching the original order. This only changes visibility values for
`aligned_back` and seam choices that lie on an exact comparator threshold.
