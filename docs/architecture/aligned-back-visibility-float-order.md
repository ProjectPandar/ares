# aligned_back visibility bias operation order

`raycast_visibility` (`OrcaSlicer/src/libslic3r/GCode/SeamPlacer.cpp:183-217`)
initializes each sample to `1.0f`, immediately adds the `spAlignedBack`
front-bias adjustment (`(normal.dot(Vec3f(0, -1, 0)) + 1.2f) * 0.5f`,
clamped), and then subtracts `decrease_step` for every blocked ray. Rounding
of that f32 recurrence differs from adding the bias after subtracting all ray
steps: on a near-tie loop in `medial-endpoint-zero/beam1-target.3mf` with
`seam_position=aligned_back` it flips the chosen seam vertex on layer 9,
changing the scarf split, the layer time, the cooling feedrates by one unit
(`F2642` vs `F2641`) and the time-based `M73` positions.

Ares `project_slice/seam_placement/visibility.rs` computes
`sample_visibility()` first and calls `adjust_visibility()` afterwards in the
non-negative branch; the negative-volume branch already initializes
`1.0 + front_bias`. The non-negative branch must add the adjustment before the
ray loop in the same order as the original. Only `aligned_back` visibility
values and seam choices on exact thresholds can change.
