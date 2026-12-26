# Base-Support Cap `Polyline::clip_end` Vector Form Spec

## Upstream Source Boundary
- **File & function**:
  - `OrcaSlicer/src/libslic3r/Polyline.cpp:61-81, 104-110` (`Polyline::clip_end`, `Polyline::clip_start`)
  - `OrcaSlicer/src/libslic3r/Fill/FillBase.cpp:2689` (`connect_base_support` long-arch `clip_start` call)

## Rust Destination Boundary
- `crates/ares-core/src/fill/base_support/caps.rs` (`clip_end`)

## Included Upstream Behavior
`Polyline::clip_end` computes the truncated interpolated endpoint along segment `v = previous - last_point` using the vector-offset form:

```cpp
(last_point + v * (distance / sqrt(lsqr))).cast<coord_t>()
```

When the clipped segment is axis-aligned (`dy == 0` or `dx == 0`), `v` has a zero component, so `last_point + v * factor` preserves the constant coordinate identically before truncation to `coord_t`.

By contrast, computing `((1.0 - t) * last_point + t * previous) as i64` can evaluate `(1.0 - t) * y + t * y` to `y - 1 ULP` (for example `32311440.999999996` for `y = 32311441`, `t = 0.27504705160472004`), which truncates toward zero to `y - 1` (a 1 nm drift on a horizontal boundary arch that shifts downstream wipe length and extrusion rounding).

Sibling `Polyline::clip_end` ports in `crates/ares-core/src/fill/base_support/arches.rs` and `crates/ares-core/src/project_slice/raft/fills/geom.rs` already use `last_point + v * factor`.

## Deferred Adjacent Behavior
- `lerp_truncating` in `crates/ares-core/src/fill/connect/contour.rs` and `crates/ares-core/src/fill/base_support/mod.rs` intentionally mirror `OrcaSlicer/src/libslic3r/Point.hpp:429` (`lerp` = `(1.0 - t) * a + t * b`) and are not changed.
- `Polyline::fitting_result` arc-clipping metadata (`Polyline.cpp:83-100`) is out of scope for `connect_base_support` polylines, which have no pre-fitted arcs.
