# Measure core v2.5.5 delta: plane normal translation

## Upstream boundary

OrcaSlicer v2.5.5 `src/libslic3r/Measure.cpp:1417-1424` (`SurfaceFeature::translate`, `Plane` case) changed only how the plane normal is transformed:

- v2.5.0: `temp_pt1 = tran * (m_pt2 + m_pt1); m_pt2 = tran * m_pt2; m_pt1 = (temp_pt1 - m_pt2).normalized();`
- v2.5.5: `m_pt1 = (tran.linear().inverse().transpose() * m_pt1).normalized(); m_pt2 = tran * m_pt2;`

`src/libslic3r/Measure.hpp`, `src/libslic3r/MeasureUtils.hpp` and the rest of `Measure.cpp` are unchanged between the two tags (`git diff v2.5.0 v2.5.5 -- src/libslic3r/Measure.cpp src/libslic3r/Measure.hpp src/libslic3r/MeasureUtils.hpp` touches only those two lines). The GUI change in `GLGizmoMeasure.cpp`/`.hpp` is deferred to the window slice and must use the v2.5.5 files.

Included: `SurfaceFeature::translate` `Plane` uses the linear-part inverse-transpose normal transform before translating the origin, matching Eigen `linear().inverse().transpose() * m_pt1` operation order. Failed-border planes keep the NaN origin but now get the transformed normal even when the origin is NaN.

Deferred: unchanged `Point`, `Edge` and `Circle` translation branches, and all GUI measure behaviour.

## Ares destination and evidence

- `crates/ares-core/src/measure/types.rs` `SurfaceFeature::translate_transform` plane branch computes the 3x3 cofactor inverse of the transform's linear part (same operation order as Eigen fixed 3x3 `inverse()`), transposes it into `mat3_vec`, normalizes the normal, then translates the origin.
- The probe (`tools/chain-probe/measure-probe.nix`) pin moves to OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`, the single pin definition in that file); W36's common pin move in TODO 677 package H updates that pin in one place. The v2.5.5 source commit hash is not repeated in this document.
- The live `orca_parity::measure` test constructs the 14 meshes in Rust and runs the v2.5.5 probe live; all match exact double bits, including non-uniform scale/mirror plane translation and the NaN-origin open sheet plane whose normal becomes valid while its origin stays NaN.
