# Random-printer G-code repairs (0.1.124)

Reduced W43 cases cover the seam spline assert and Householder empty-tail step, the automatic-brim thermal length table, and the belt fan-off before a `force_no_extrusion` wipe (`GCode.cpp:10131`).

The belt fixture variants `seam_slope_type = external`, `zaa_enabled = 1` and both together each show 0 differing G-code lines against the original, so no extra contour/scarf belt mark test is needed.
