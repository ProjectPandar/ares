# Multiline Fill Expansion Offset Narrowed to Float Before `coord_t` Truncation (`FillRectilinear.cpp:3011`)

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Fill/FillRectilinear.cpp:3011`:
  - `ExPolygonWithOffset poly_with_offset_base(surface->expolygon, 0, float(scale_(this->overlap + 0.5 * params.multiline * this->spacing)));`
  - `scale_()` computes the expansion as a double; the explicit `float(...)` narrows it to binary32 before the `ExPolygonWithOffset` constructor converts the argument to `coord_t` by truncation.
- `OrcaSlicer/src/libslic3r/Fill/FillRectilinear.cpp:3024-3032`:
  - The rotated multiline sweeps use that expanded polygon; the contraction separately passes `-float(scale_(0.5 * this->spacing))` as a float.

## Ares Destination Boundary

- `crates/ares-core/src/fill/multiline.rs::fill_surface_with_overlap_removal`:
  - Narrow the scaled expansion offset to `f32` before truncating to `i64`, matching the upstream `float(...)` rounding before `coord_t` conversion.
  - Keep the existing contraction path unchanged; it already uses the binary32 value.

## Included Upstream Behavior

- Grid, Cubic, Triangles, and other multiline fill paths clip their raw fill lines against the upstream expanded polygon, including the one-unit anchor-line endpoints that determine near-tied internal bridge directions.
- The equal-heights Grid internal bridge chooses the Native diagonal on layer 5, and the by-object Cubic path order, endpoints, and internal bridge line up with Native.

## Deferred Upstream Behavior

- Single-line fill generators, concentric/ironing offsets, and non-multiline expand paths keep their existing source-matched float conversions.
