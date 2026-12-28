# Flush Volume Luminance Threshold Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/FlushVolCalc.cpp:122-127`
  (`FlushVolCalculator::calc_flush_vol`): computes `get_luminance(src_r, src_g, src_b)`
  and `get_luminance(dst_r, dst_g, dst_b)` on raw `unsigned char` (`0..=255`)
  RGB channel values converted directly to `float` (`0.0..=255.0`), then
  compares them against `dark_color_thres = 180.f / 255.f` and
  `light_color_thres = 75.f / 255.f` before applying the `1.3` multiplier when
  `m_flush_dataset != 0`.

## Rust Destination Boundary

- `crates/ares-core/src/options/flush_volume/mod.rs:46-50` (`calculate`): pass
  unnormalized `from.map(f32::from)` and `to.map(f32::from)` to `luminance`
  instead of dividing each channel by `255.0`, matching
  `FlushVolCalc.cpp:124-125` while leaving `geometric_volume` (which explicitly
  normalizes `/ 255.0f` at `FlushVolCalc.cpp:47-52`) unchanged.

## Included and Deferred Behavior

- **Included:** Exact upstream `FlushVolCalculator::calc_flush_vol` transition
  volumes for non-zero flush datasets (`m_flush_dataset != 0`), affecting both
  `; flush_volumes_matrix = ...` in emitted G-code and `flush_volumes_matrix`
  in exported `Metadata/project_settings.config`.
- **Deferred:** None; the upstream luminance scale bug is replicated faithfully
  for byte-identical `flush_volumes_matrix` parity against Native 2.5.0.
