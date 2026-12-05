# SPEC: Rectilinear by-lines contour offset deltas

Upstream: OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream contract

Port the two `ExPolygonWithOffset` deltas computed by
`OrcaSlicer/src/libslic3r/Fill/FillRectilinear.cpp::FillRectilinear::fill_surface_by_lines`.
The outer offset defines the contour from which the inner contour is cut.
A one-unit change to the outer delta can therefore move both contours even
when the inner delta relative to the source is unchanged.

1. **Scale in `double`, then cast each result to `float`.** The call at
   `Fill/FillRectilinear.cpp:2772–2777` passes these two expressions:

   ```cpp
   float(scale_(this->overlap - (0.5 - INFILL_OVERLAP_OVER_SPACING) * this->spacing))
   float(scale_(this->overlap - 0.5f * this->spacing))
   ```

   `INFILL_OVERLAP_OVER_SPACING` is `0.45f` (`Fill/FillRectilinear.cpp:2760`).
   Widen that binary32 value to binary64 for the subtraction from the
   `double` literal `0.5`. Do not substitute a binary64 `0.45`. In the inner
   expression, `0.5f` is exactly representable and is widened for the
   multiplication by `spacing`. Both `spacing` and `overlap` are `coordf_t`
   (`Fill/FillBase.hpp:147–149`), an alias of `double` (`libslic3r.h:51`).
   `scale_` divides by the active `double SCALING_FACTOR`
   (`libslic3r.h:80,106`). Cast each scaled result to binary32 only after
   the division.
2. **Convert both floats to coordinates at constructor entry.**
   `ExPolygonWithOffset` takes `coord_t aoffset1` and `coord_t aoffset2`
   (`Fill/FillRectilinear.cpp:409–415`), so the binary32 arguments truncate
   toward zero to signed 64-bit coordinates (`libslic3r.h:48`). The constructor
   bypasses the outer offset when `aoffset1 == 0`, otherwise passing
   `float(aoffset1)` to `offset`. It only shrinks the outer contour when
   `aoffset2 < 0`, passing `float(aoffset1 - aoffset2)` to `shrink`
   (`Fill/FillRectilinear.cpp:437–439`). The subtraction is integer arithmetic
   **before** that cast. `shrink` negates the binary32 delta for `offset`
   (`ClipperUtils.hpp:405–407`). Both calls retain the miter join and default
   miter limit of 3 (`Fill/FillRectilinear.cpp:425,437–439`,
   `ClipperUtils.hpp:40`).

## Rust destination and scope

In `crates/ares-core/src/fill/rectilinear/surface.rs:219–237`, replace the
current `scaled_offsets` approximation with the two source expressions and
preserve the checked binary32-to-`i64` boundary. `checked_scaled_f32` today
scales in `f64`, then does `as f32 as i64 as f32`. It already truncates after
rounding to binary32 for representable inputs. Its outer expression uses
binary64 `0.45`, however, and returning `f32` discards the integer boundary
before the inner delta is formed.

Carry the two checked `i64` values from `scaled_offsets` through `fill_surface`
(`surface.rs:97–99`) to `prepare_rectilinear_contours` and `prepare_contours`
(`crates/ares-core/src/fill/rectilinear/segments.rs:93,204–224`). Replace the
current `f32` subtraction `inner_offset - outer_offset` at `segments.rs:220`
with the source sequence: subtract inner from outer in coordinates, cast the
result once to `f32`, then negate it for the signed offset API. Keep the
existing zero-outer and negative-inner decisions at the coordinate boundary.
Preserve the out-of-range error rather than relying on saturation or porting
undefined C++ conversions or overflow.

This slice replaces only delta calculation and consumption in the shared
by-lines contour path. It does not change rotation, contour cleanup or area
filtering policy, Clipper configuration, scanline intersection rounding,
path ordering, extrusion arithmetic, or multiline dispatch.

## Verification for the implementation

- Replay the existing stock 20 mm cube case E0568 using the pinned presets:
  `Meltingplot CHX 350 1.0 nozzle`, `0.48mm Optimal 1.0 nozzle @Meltingplot CHX 350`,
  and `Meltingplot PLA @1.0 nozzle`. On the diagnosed revision the source and
  rotated contours matched, but Native used outer delta `-52500` and Ares
  used `-52499`. Both used `-525000` for the inner delta relative to the source.
  These values locate the divergence, not the acceptance criterion. Reproduce
  the mismatch on the implementation base before changing production code.
  If it does not reproduce, stop and reassess the premise.
- In both official and seeded lanes, require successful Native and Ares CLI
  slices and equality of the entire ordered G-code byte stream under the
  existing stock-cube comparison. Preserve its existing producer and vendor
  timestamp normalization only. Do not add exclusions or replace the
  comparison with selected lines or private geometry assertions. Compare to
  Native at runtime; do not commit its output.
- Run broad paired parity against the same base and implementation in both
  lanes. This path affects every rectilinear fill that uses by-lines, not just
  the stock cube. Include sparse and solid Rectilinear, Monotonic and
  MonotonicLine, and by-lines Zag variants. Check for newly differing cases
  even if E0568 matches. Multiline is outside the port but should remain
  covered by the broad comparison.
