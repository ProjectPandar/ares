# Multi-Region Elephant-Foot Closing Radius (`PrintObjectSlice.cpp:1535`)

## Upstream Source Boundary
- **File**: `OrcaSlicer/src/libslic3r/PrintObjectSlice.cpp`
- **Function**: `PrintObject::slice_volumes()` (`:1532-1548`)
- **Behavior**: Inside the per-`PrintObject` compensation pass, when a layer has multiple regions and `min_growth < 0.f || elfoot > 0.f`, upstream computes the closing epsilon from the **current object's** `slice_closing_radius`:
  ```cpp
  const float eps = float(scale_(m_config.slice_closing_radius.value) * 1.5);
  if (elfoot > 0.f) {
      ExPolygons expolygons_to_compensate = offset_ex(layer->merged(eps), -eps);
      ...
  }
  ```

## Ares Destination Boundary
- `crates/ares-core/src/project_slice/compensation/prepare.rs` (`apply_project_compensation`)
- `crates/ares-core/src/project_slice/compensation.rs` (`apply_object_compensation`)
- `crates/ares-core/src/project_slice/compensation/multi_region.rs` (`apply`)

## Root Cause & Replacement
`apply_project_compensation` previously scanned the plate with `.find(...)` to compute a single `closing_epsilon: Option<f32>` from the first multi-region object matching `xy_contour.min(xy_hole) < 0.0 || layers.any(is_some)` and forwarded that plate-wide value to every object, overriding each object's own `prepared.closing_radius_mm` in `multi_region::apply`. When two multi-region objects on one plate have different per-object `slice_closing_radius` values (e.g. `0.01` vs `0.4`), the second object inherited the first object's epsilon and failed to close its multi-region seam before elephant-foot compensation.

Remove the plate-wide `closing_epsilon` override so `multi_region::apply` always derives `eps = (scale.scaled_delta(prepared.closing_radius_mm) * 1.5) as f32` from each object's own `PreparedObjectCompensation`.

## Scope
- **Included**: Per-object `closing_epsilon` computation in multi-region elephant-foot compensation across multi-object plates (including when an earlier multi-region object has negative XY compensation without EFC).
- **Deferred**: Adjacent `PrintObjectSlice.cpp` / `Slicing.cpp` / `bbs_3mf.cpp` slices are handled in their own dedicated commits.
