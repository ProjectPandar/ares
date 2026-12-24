# B5: zaa_min_z boundary tolerance

Upstream: `libslic3r/PrintObjectSlice.cpp:56-80` (`compute_slice_z`) accepts `slice_z` outside `[lo, hi]` only by `is_approx` (`libslic3r.h:318-323`, absolute difference `< EPSILON`) and returns the unrounded `lo + z_offset`. Ares `project_slice/layers.rs::planned_layers_with_zaa` now applies `is_approx` to both bounds and returns the raw `slice_z`.
