# Quadric edge collapse slice

## Source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`),
`src/libslic3r/QuadricEdgeCollapse.cpp` and `QuadricEdgeCollapse.hpp`,
plus `src/libslic3r/MutablePriorityQueue.hpp`
(`MutableSkipHeapPriorityQueue`, block size 32, `ResetIndexWhenRemoved=false`).
These three files are unchanged between v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) and v2.5.5; the v2.5.0-v2.5.5
difference in this area is only the Simplify menu/suggestion text added to
`GUI_Factories.cpp` and `NotificationManager.cpp` (`79cdd048` version bump;
2.5.5 notification wording is ported in slice 2).

The ported entry point is `Slic3r::its_quadric_edge_collapse` and all of its
private helpers in namespace `QuadricEdgeCollapse`:

- `SymMat` (double symmetric 4x4 quadric, 10 coefficients), plane quadric
  from triangle normal, error and determinant in double;
- `init`: triangle normals (`Vec3d` cross then normalize, narrow to `Vec3f`),
  triangle quadrics, per-vertex quadric sums, vertex-to-triangle offsets and
  reverse edge references, and per-triangle minimum-edge error;
- the mutable skip-heap queue: exact miniheap address layout, padding slots,
  `push`/`pop`/`remove`/`update` sift behavior and `!less(parent, child)`
  tie handling, with `less` only comparing `Error::value` by strict `<`;
- the edge-collapse loop: canonical `vi0 < vi1`, determinant-based vertex
  placement and fallback to endpoint/midpoint errors, twin edge lookup,
  reorder of edge references, degenerate/no-volume/flip rejection, retry of
  the next edge in a rejected triangle, triangle rewrite and neighbor array
  compaction (`change_neighbors`), error recalculation, deleted triangle
  flags, early exit on `max_error`, and final compact of vertices/triangles;
- input guards (`triangle_count >= indices.size` or `max_error <= 0` returns
  untouched), `nullptr` cancel/status callbacks and `nullptr` max_error
  (`float::MAX`, not written back);
- `throw_on_cancel` checks in the same init/loop positions, including the
  duplicate check in the error loop, and progress scaling:
  `round(percent * 10 / 100)` during init/final `status_fn(10)`, then
  `round(10 + 90 * (1 - reduced))` during collapse, throttled by
  `max(16, reduce_count / 90)`.

Numerical fidelity notes:

- vertices are `Vec3f` (`f32` storage), normals/quadrics/vertex positions use
  `Vec3d`/`double`; only final vertex position is narrowed with `cast<float>`;
- Eigen's fixed 3-vector reductions order differs by scalar: the ported
  `Vec3f` dot/squaredNorm uses `x*x + (y*y + z*z)` and `Vec3d` uses
  `(x*x + y*y) + z*z`; cross products are the three-component difference of
  products; normalization divides by `sqrt(squaredNorm)` only when positive;
- error values stored in the queue are `f32`, errors returned through
  `max_error` and last-collapsed-error are `f32`.

## Rust boundary

New module below `crates/ares-core/src/geometry/quadric_edge_collapse/`
(public entry re-exported from `ares_core`):

- `tests` in `crates/ares-cli/tests/orca_parity/quadric_edge_collapse.rs`
  exercise it through `native_environment::binary("ARES_SIMPLIFY_MESH_BIN")`;
- `tools/chain-probe/simplify-mesh.nix` and `simplify-mesh.cpp` build a
  reference executable that links the original, unmodified
  `QuadricEdgeCollapse.cpp` from the pinned v2.5.5 source with the original
  Eigen 3.4.1 and oneTBB, using shim headers only for the unrelated
  `TriangleMesh`/`Point`/`libslic3r` declarations;
- the parity test feeds identical raw indexed meshes (f32 vertices, u32
  triangles) to both implementations and compares output bytes vertex for
  vertex and triangle for triangle, `max_error` bits, progress and cancel
  behavior, and elapsed CPU/wall time.

Deferred to slice 2: browser Simplify tool state, levels/ratio UI, wasm
worker progress/cancel, undo/notification, painting/connector loss.

## Verification

The parity suite covers `bigfile/ball.stl` when
`ARES_SIMPLIFY_MESH_BIG_STL` is set, several repository parity STL/3MF meshes,
open and non-manifold meshes, duplicate vertices, targets 1%, 10%, 50%, 99%,
count 0 with the gizmo's five error limits (1e-3, 1e-2, 0.1, 0.5, 1.0), and
cancellation in the middle (callback count/partial output). Timings are
recorded before adding any optimization and the port must not be slower than
the reference.
