# Measure core S1: feature-domain types, plane partition and border walk

## Upstream boundary

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Measure.hpp:24-238`: `SurfaceFeatureType`, `SurfaceFeature`, `Measuring` API and result structs.
- `src/libslic3r/Measure.cpp:104-313`: `MeasuringImpl::update_planes` — float face normals, connected-normal plane flood fill (component tolerance `0.001`), sorted facet lists, half-edge border walk; open/broken edges clear all borders of a plane (`PLANE_FAILURE`).
- `src/libslic3r/SurfaceMesh.hpp:36-155`: halfedge source/target/next/opposite/around-target traversal.
- `src/libslic3r/MeshSplitImpl.hpp:233-281`: `create_face_neighbors_index` pairs opposite-direction shared edges (`its_face_neighbors`).

## Ares destination and limits

- `crates/ares-core/src/measure/types.rs`: f64 `Vec3` (Eigen-compatible operation order), feature/result/assembly data structures, projection helpers, feature translation.
- `crates/ares-core/src/measure/topology.rs`: compact `u32` neighbor table (`12 B/face`, `u32::MAX` sentinel) reproducing `create_face_neighbors_index`, plus the halfedge walk of `plane_borders`.
- `crates/ares-core/src/measure/planes.rs`: `Measuring<'a>` borrowing `&[Point3d]` and `&[[u32; 3]]` — no mesh copy; builds face normals (via existing `geometry::mesh_normals::face_normal`), plane partition and borders in `Measuring::new`; drops normals/neighbors after the border pass. Facets and borders are stored flat (one data array plus `u32` offsets per kind), preserving upstream plane order and sorted facet order; see `measure-core-flat-plane-storage.md`. Feature extraction and measurement live in S2/S3.
- Plane centring on an empty/failed border retains C++ division-by-zero `NaN`; no JSON/text/UI serializer may panic on it (the probe encodes it as `"nan"`, and later slices must format non-finite values safely).
- Out of scope for S1: feature extraction (S2), measurement queries/assembly actions (S3), session/wasm/web (S4-S6), edit-to-scale (S5), Assembly tool and `DesignSketchTool` (deferred).

## Verification

The E2E probe (`tools/chain-probe/measure-probe.nix` compiling real `Measure.cpp`, `Geometry/Circle.cpp` and the `TriangleMesh.cpp`/`MeshSplitImpl.hpp` neighbour/normal functions cut verbatim by `measure-probe-cut.py` with the original release flags, not whole libslic3r) compares live: `crates/ares-cli/tests/orca_parity/measure/` constructs the meshes in Rust, feeds the same JSON to the probe and to `ares_core::measure`, and compares exact doubles, including `num_planes`, sorted triangle indices, borders/features and failed-border NaN cases (`open_sheet`, `nonmanifold`). No recorded probe outputs or fixture files are committed; the test runs in the `orca_parity` suite with `ARES_ORCA_MEASURE_BIN` (missing variable skips like other oracle probes).
