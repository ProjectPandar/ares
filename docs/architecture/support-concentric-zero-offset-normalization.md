# Support Interface `FillConcentric` Zero-Delta Offset Normalization

## Upstream owner and Rust destination

This is a source-cited `libslic3r` `FillConcentric` rewrite slice, not an Ares-owned infill policy.

- `OrcaSlicer/src/libslic3r/Fill/FillBase.cpp:134` applies the initial inward offset `offset_ex(surface->expolygon, float(scale_(this->overlap - 0.5 * this->spacing)))` per surface component.
- `OrcaSlicer/src/libslic3r/Fill/FillConcentric.cpp:49` unconditionally calls `ExPolygons contracted = offset_ex(expolygon, -float(scale_(0.5 * (params.multiline - 1) * this->spacing)));` on each component before emitting the outermost rings and entering the `offset2_ex` loop (`FillConcentric.cpp:54-57`), even when `params.multiline == 1` (`delta == -0.0f`).
- `OrcaSlicer/src/libslic3r/ClipperUtils.cpp:636-637` routes `offset_ex` through Clipper2's `ClipperOffset`, which re-normalizes vertices on curved-corner contours even when `delta == 0.0f`.

Exact Rust destination:
- `crates/ares-core/src/project_slice/raft/fills/patterns/concentric.rs:10-55` (`concentric`), matching the unconditional zero-delta contraction already implemented in `crates/ares-core/src/fill/concentric_sparse.rs:91-101`.

## Defect and scope

`raft/fills/patterns/concentric.rs:24` initialized `let mut last = vec![component];` directly without calling `offset_expolygon(&component, 0.0, JoinType::Miter, 3.0)?`. On curved support interface contours (such as concentric support interface on `Voron_Design_Cube_v7.drc` with `make_overhang_printable = 1`), skipping the unconditional zero-delta `ClipperOffset` pass shifted corner vertices by `0.001-0.002 mm` on both the outermost contracted ring and subsequent `offset2_ex` rings.

- **Included:** Run `offset_expolygon(&component, 0.0, JoinType::Miter, 3.0)?` for `last` in `raft/fills/patterns/concentric.rs` before collecting `loops` and running `offset2_ex`, matching `FillConcentric.cpp:49-57`.
- **Deferred / out of scope:** `FillConcentric` corner smoothing (`FillConcentric.cpp:65-76`) and Arachne concentric solid fill (`FillConcentric.cpp:115-201`) are unused under `SupportCommon`'s default `FillParams`.
