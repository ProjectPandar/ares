# Organic tree double-wall area threshold

## OrcaSlicer boundary

- `OrcaSlicer/src/libslic3r/Support/SupportParameters.hpp:203-205`,
  `SupportParameters::SupportParameters`: computes the double-wall area
  threshold from `tree_support_wall_count` alone:
  - `tree_support_wall_count > 1`: `0.1` (force double walls everywhere)
  - `tree_support_wall_count == 0` (Auto): `0.25 * sqr(scaled<double>(5.0)) * M_PI`
  - `tree_support_wall_count == 1`: `std::numeric_limits<double>::max()`
- `OrcaSlicer/src/libslic3r/Support/SupportCommon.cpp:717-719, 1955-1958`,
  `generate_support_toolpaths` and `tree_supports_generate_paths`: for
  `smsTreeOrganic` with `smpNone` or `smpDefault` base pattern, passes
  `support_params` unchanged to `tree_supports_generate_paths`. Unlike the
  non-organic `TreeSupport.cpp:1816-1817` `need_extra_wall` path, organic
  tree support has no `print_z > 100.0` override.

## Rust boundary

- `crates/ares-core/src/project_slice/support_material/toolpath_cache/base.rs`,
  `LayerCache::fill_grid_base_extrusions`: previously overrode
  `tree_double_wall_area` to `0.1` whenever `organic && base.source.print_z(geometry) > 100.0`,
  forcing double walls on every organic tree branch slice above `Z = 100 mm`
  even when `tree_support_wall_count` is `0` (Auto, branch diameter `< 5 mm`)
  or `1`. It now delegates unconditionally to
  `tree_double_wall_area(input.object.tree_support_wall_count.0, 1.0 / input.scale.factor())`,
  matching `SupportParameters.hpp:203-205` and `SupportCommon.cpp:1955-1958`.

## Included and deferred

Included: removing the spurious `print_z > 100.0` organic override in
`toolpath_cache/base.rs::fill_grid_base_extrusions`.
Deferred: nothing of `SupportParameters.hpp:203-205` or `SupportCommon.cpp:1955-1958`.

Verification:
`runner/tree_support/organic_double_wall_threshold.rs` slices a 24-triangle
106 mm-tall overhang tower under organic tree support (`tree_support_wall_count = 0`),
comparing complete output against native OrcaSlicer above `Z = 100 mm`.
