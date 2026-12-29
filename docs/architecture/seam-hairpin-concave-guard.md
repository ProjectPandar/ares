# Seam placement hairpin concave guard

## Upstream behavior

`SeamPlacer.cpp::place_seam` resolves an inner-wall seam at the nearest
external candidate. When the candidate is a concave corner and the final
seam position is near the candidate, it pushes the seam into the concave
corner (`SeamPlacer.cpp:2401-2417`). The snap is guarded by
`beta_angle = cos(local_ccw_angle / 2.0f)` and
`min_concave_beta_angle = 0.05f`: corners sharper than about 174 degrees are
hairpins, where the snap would move the point millions of millimetres away,
so they take the convex projection branch instead.

## Ares correction

`seam_placement/placement.rs::place_loop` now computes `beta_angle` once
and requires `beta_angle > 0.05` for the concave snap. For the hairpin
candidate the loop seam stays the perpendicular projection onto the inner
wall edge instead of snapping to the corner.

## Witness

`tests/parity/rim-inside-both/witness.3mf`: the anchored two-rim project
whose layer at body Z5.2 has a hairpin outer candidate. Official 2.5.5
projects the seam to `105.703/109.367`; before this guard Ares snapped to
`105.696/109.376` (five differing lines at that layer). With the guard the
whole output matches 2.5.5.
