# Plain `--export-3mf`: rotated single build item through the default arrange

## Boundary and upstream behavior

On the default arranged plain route, a single rotated build item is
recomposed by Native's arrange: `ModelInstance::get_arrange_polygon`
(`bbs_3mf.cpp:3920-3933`) extracts the Z rotation,
`apply_arrange_result` (`Model.hpp:1531-1538`, via
`ModelArrange.cpp:52`) writes it back with `set_rotation(Z, rotation)`,
and `Geometry::Transformation` rebuilds the matrix through the
quaternion `rotation_transform` (`Geometry.cpp:348-359`), so a parsed
90° matrix exports with epsilon entries (`2.22044605e-16`) instead of
exact zeros. This is pre-existing for single mesh objects too; the
multi-object arrange path already recomposes the same way in Ares
(`plater/arrange_job/finalize.rs:15-33` through
`transformation::with_axis_rotation` over the quaternion
`rotation_transform`, `plater/eigen.rs:131-137`) and matches.

Rust destination: the arrange decision in
`crates/ares-core/src/project/export/geometry/load.rs`, plumbed from
the CLI `--arrange` mode through
`CliUnsliced3mf::export_with_refresh_and_overrides`
(`crates/ares-core/src/project/export/saved_presets.rs`) and
`crates/ares-cli/src/export_3mf.rs`. The `--arrange 0` (disabled) mode
keeps the current ground path byte-for-byte, matching the existing
`plain_build_transform` witnesses.

## Current Ares gap

The plain route arranges only when several objects or instances are
present, so a single rotated instance keeps its parsed exact matrix
through `PlainBuildTransform::ground` and exports `0` where Native
exports the recomposed epsilon (census: `gen-comp-single-rotitem`,
Native `2.22044605e-16 1 0 -1 2.22044605e-16 0`, Ares `0 1 0 -1 0 0`).

## Contract

1. On the default (not `--arrange 0`) non-bbl plain route, a single
   instance whose transform carries a rotation also takes the CLI
   arrange outcome, so its matrix is recomposed by the same ported
   quaternion composition arrange already uses for several objects —
   the epsilon falls out of the arithmetic, with no special case.
2. Identity single instances keep the ground path; `--arrange 0`
   inputs keep it regardless of rotation; bbl-family inputs are
   unchanged (Native does not arrange them).

## Included and deferred behavior

Included: the rotated single-item components witness (default
arrange, both lanes). Deferred: scale/mirror-only single instances
(no witness; arrange recomposition there is exact-diagonal), and
STL-input rotation (no build-item transform exists on that route).

## Verification

Public-API parity case over the generated rotated single-item input:
both binaries with the plain `--export-3mf` argv (no presets, no
`--arrange` flag) in both lanes, strict member compare with the plain
components accommodations. The existing `--arrange 0` rotated cases
(`plain_build_transform`) stay green through the disabled plumbing.
