# Measure core S2: border features, circle fitting and hover selection

## Upstream boundary

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Measure.cpp:64-83,314-547`: `get_center_and_radius` and `extract_features` — whole-border circle/polygon fit (RANSAC iterations 2/4/6 by vertex count), equal-angle/equal-length arc runs, circle acceptance (`err < 0.05`, uniform side lengths `0.01`, arc `length/radius > 0.9*PI/2`, circular segment >=5 vertices), adjacent edge merge, circles-before-edges-before-plane feature order.
- `src/libslic3r/Geometry/Circle.cpp:119-147`, `Geometry/Circle.hpp:19-38`: deterministic default-seeded `std::mt19937` RANSAC and circumcenter with collinear fallback.
- `src/libslic3r/MeasureUtils.hpp:362-389`: `get_orthogonal`.
- `src/libslic3r/Measure.cpp:549-619,624-698`: lazy per-plane extraction, `get_feature` hover limit `0.5`, first-feature tie order, edge endpoint promotion (0.025..0.5 mm, 10% edge length), plane fallback, `only_select_plane`.
- `src/libslic3r/Measure.cpp:1375-1454`: `SurfaceFeature::translate` for points, edges (+ extra point), circles (normal + radius recomputation), planes.

## Ares destination and limits

- `crates/ares-core/src/measure/circle.rs`: MT19937 (default seed 5489), libstdc++ selection-sampling `std::sample` reproduction, `circle_center`/RANSAC and plane-to-XY center fit.
- `crates/ares-core/src/measure/ops.rs`: Eigen-order `Quaternion::from_two_vectors`/vector rotation, orthonormal basis, plane/line helpers.
- `crates/ares-core/src/measure/features.rs`: `ensure_features`, `extract_features`, `get_feature`; lazy extraction per plane; preserves plane feature order and NaN origin for failed borders.
- `crates/ares-core/src/measure/planes.rs` exposes `get_plane_features` and `get_feature`; no mesh copy; feature caching per plane only.
- Out of scope: measurement queries (S3), session/UI (S4-S6), edit-to-scale (S5), Assembly and `DesignSketchTool`.

## Verification

The live `orca_parity::measure` probe comparison includes whole circles at 9, 24 and 120 border points (RANSAC iteration buckets <10, <100, >=100), regular 5/8-gon polygon edges with extra center point, `arc_d` accepted semicircle plus chord, `small_arc` rejected 45-degree arc, `tube` concentric circles, open/non-manifold failures (NaN plane origin handled as `"nan"`), hover clicks (edge, endpoint promotion, plane fallback, only-select-plane), equal-distance tie order clicks, and identity/translation/rotation/nonuniform-scale/mirror transforms, comparing exact double bits against the upstream probe.
