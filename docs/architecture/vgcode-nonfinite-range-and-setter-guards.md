# libvgcode Non-Finite Setter and ColorRange Guards

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream Boundaries

1. **NaN-Safe Radius and Dim-Brightness Setters**
   - Upstream: `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:1602-1607,1937-1948`.
   - `set_travels_radius`, `set_wipes_radius`, and `set_dim_previous_layers_brightness` reject `NaN` inputs instead of propagating `NaN` through `f32::clamp`, while continuing to clamp finite and infinite out-of-range values to their upstream bounds (`[MIN_TRAVELS_RADIUS_MM, MAX_TRAVELS_RADIUS_MM]`, `[MIN_WIPES_RADIUS_MM, MAX_WIPES_RADIUS_MM]`, `[0.0, 1.0]`).
   - Destination: `crates/ares-vgcode/src/viewer/heights_widths.rs`, `crates/ares-vgcode/src/viewer/layer_colors.rs`.

2. **Non-Finite and Extreme-Magnitude Safety in `ColorRange` and `round_to_bin`**
   - Upstream: `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:47-63`, `OrcaSlicer/src/libvgcode/src/ColorRange.cpp:17-130`.
   - `ColorRange::update` ignores non-finite (`NaN`/`±Inf`) values so they neither increment `count` nor poison `[min, max]`.
   - `round_to_bin` preserves non-finite inputs unchanged (skipped by `ColorRange::update`) and bypasses `i64` rounding when `|value * scale| >= i64::MAX as f64`, avoiding `i64` saturation artifacts while keeping the exact upstream `SCALE`/`INVSCALE`/`THRESHOLD`/`fast_round_up` arithmetic for all normal values.
   - `ColorRange::get_values` returns an empty vector when the range is unset (`count == 0`) or has non-finite/inverted bounds (`min > max`), avoiding `NaN`/`-Inf` legend tick outputs.
   - Destination: `crates/ares-vgcode/src/color_range.rs`.

## Included vs Deferred

- **Included:** `NaN` guards in `set_travels_radius`, `set_wipes_radius`, `set_dim_previous_layers_brightness`; non-finite and `i64::MAX`-overflow guards in `ColorRange::update` and `round_to_bin`; empty-vector return in `ColorRange::get_values` for unset/invalid ranges.
- **Deferred:** Upstream `GCodeProcessor` token parsing of malformed `NaN`/`Inf` numeric coordinates (tracked separately outside `ares-vgcode`).
