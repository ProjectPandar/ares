# Measure core S3: distances, angles, xyz/assembly data

## Upstream boundary

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Measure.cpp:703-854`: `angle_edge_edge`, `angle_edge_plane`, `angle_plane_plane` (`Eigen::Quaterniond`, `Hyperplane`, `ParametrizedLine`, 2x3 `colPivHouseholderQr` intersection point).
- `src/libslic3r/Measure.cpp:856-1320`: `get_measurement` for all ordered type pairs (`Point`, `Edge`, `Circle`, `Plane`), `deal_circle_result` branches, strict vs infinite distance semantics, edge/circle-plane recursion over `world_plane_features`.
- `src/libslic3r/Measure.cpp:1322-1337`: `can_set_xyz_distance` (`Point-Point`, `Circle-Circle` only).
- `src/libslic3r/Measure.cpp:1339-1373`: `get_assembly_action` plane/plane flags, signed parallel distance and angle radians (mutating assembly setters remain deferred with the Assembly tool).
- `src/libslic3r/MeasureUtils.hpp:20-360`: `Polynomial1` and `RootsPolynomial` (Cauchy bound, recursive derivative isolation, 128-iteration bisection) used by circle-circle distance.

## Ares destination and limits

- `crates/ares-core/src/measure/angles.rs`: edge-edge/edge-plane/plane-plane angle geometry and fixed 2x3 column-pivoted Householder QR solve matching Eigen operation order.
- `crates/ares-core/src/measure/polynomial.rs`: polynomial arithmetic and root finder.
- `crates/ares-core/src/measure/circle_distance.rs`: GTE `DistCircle3Circle3` adaptation (degree-8 polynomial, 128-iteration roots, unique sorted roots, candidate ordering, parallel analytic branches).
- `crates/ares-core/src/measure/distance.rs`: all pair cases, `can_set_xyz_distance`.
- `crates/ares-core/src/measure/assembly.rs`: `get_assembly_action` (data only).
- `crates/ares-core/src/measure/mod.rs` exports the public `get_measurement`, `can_set_xyz_distance`, `get_assembly_action`.
- Out of scope: session/wasm/web (S4-S6), edit-to-scale/move (S5), Assembly tool actions and `DesignSketchTool`.

## Verification

The live `orca_parity::measure` probe pair comparison compares exact doubles (bit strings) for filtered pairs across all constructed transforms: point-point/edge/circle/plane, edge-edge/edge-circle/edge-plane, circle-circle parallel and nonparallel branches, circle-plane coplanar and edge-list, plane-plane parallel and angled; both `deal_circle_result` values; `can_set_xyz_distance`; and `get_assembly_action` flags/signed float distance/angle radians. Non-finite outputs serialize as `"nan"`/`"inf"` strings and must never break JSON/text formatting.
