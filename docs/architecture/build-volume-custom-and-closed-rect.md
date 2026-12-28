# BuildVolume Rectangle Area Classification and Custom Bed Containment

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/BuildVolume.cpp:30-45`: `BuildVolume::BuildVolume` scales `printable_area` via `Polygon::new_scale`, computes `m_convex_hull`, `m_bbox`, and signed polygon area `m_area = m_polygon.area()`, and classifies the bed as `BuildVolume_Type::Rectangle` when `printable_area.size() >= 4 && std::abs(m_area - double(m_bbox.size().x()) * double(m_bbox.size().y())) < sqr(SCALED_EPSILON)`.
- `OrcaSlicer/src/libslic3r/BuildVolume.cpp:77-92`: When a polygon with at least 3 vertices is neither `Rectangle` nor `Circle`, upstream classifies it as `BuildVolume_Type::Convex` if `(m_convex_hull.area() - m_area) < sqr(SCALED_EPSILON)` and otherwise `BuildVolume_Type::Custom`, initializing the convex-hull containment decomposition for both.
- `OrcaSlicer/src/libslic3r/BuildVolume.cpp:417-422` and `OrcaSlicer/src/libslic3r/Model.cpp:4008-4010`: `ModelInstance::calc_print_volume_state` dispatches `BuildVolume_Type::Convex` and `BuildVolume_Type::Custom` to `BuildVolume::object_state`, which tests transformed mesh vertices against the convex hull of `printable_area` for both `Convex` and `Custom`.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/state/print_volume/convex.rs`: Replace the 4-corner axis-aligned check with scaled signed polygon area helpers matching `BuildVolume.cpp:30-41,79` (`is_scaled_rectangle`, `is_convex_polygon`).
- `crates/ares-core/src/project_slice/state/print_volume.rs`: Replace the temporary `BedShape::Unported` bypass with `BedShape::Custom { hull: Vec<[f64; 2]> }` and dispatch both `BedShape::Convex { hull }` and `BedShape::Custom { hull }` to `object_state_convex`.
- `crates/ares-core/src/plater/scale_to_fit.rs`: Update the `BedShape` match arm from `BedShape::Unported` to `BedShape::Custom { .. }` (no-op, matching `Selection::scale_to_fit_print_volume`).

## Included Behavior

- Classifying 5-point closed rectangular beds (such as `Qidi X-Plus 5 0.4 nozzle`) and rectangular polygons with collinear edge vertices as `BedShape::Rectangle`.
- Classifying non-rectangular, non-circular beds with at least 3 vertices (such as `Artillery M1 Pro 0.2 nozzle` and concave L/U-shaped beds) as `BedShape::Convex` or `BedShape::Custom` using `m_convex_hull.area() - m_area < sqr(SCALED_EPSILON)`.
- Applying convex-hull per-vertex containment (including ceiling height and below-bed classification) to `BedShape::Custom` in `PrintVolume::object_state`.

## Deferred Adjacent Behavior

- Triangle-edge bed-plane intersection clipping in `object_state_templ` (`BuildVolume.cpp:349-374`).
- Rectangular `volume_state_bbox` sunken-object `build_volume.max.z()` check (`BuildVolume.cpp:429-440`), tracked separately.
- Multi-extruder `check_object_state_with_extruder_area` (`BuildVolume.cpp:447-500`).
- `scale_to_fit` support for `Convex` and `Custom` bed shapes (`Selection.cpp:1534-1580`).
