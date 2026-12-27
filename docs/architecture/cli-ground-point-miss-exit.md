# Missed `--ground-face-point` is an invalid-parameter exit on every route

## Decision

`OrcaSlicer.cpp:5136-5139` reports a ground-face point that no object contains
as `CLI_INVALID_PARAMS` (`-2`, shell exit 254), with the invalid-parameters
report and no export archive. The `--assemble --export-3mf` route in
`crates/ares-cli/src/export_3mf/assemble.rs` previously wrapped every core
error, including `SliceError::GroundFacePointMiss`, as
`CLI_EXPORT_3MF_ERROR` (`-13`, shell exit 243) with an extra
`Failed exporting 3mf files.` prefix.

## Ares boundary

Map `SliceError::GroundFacePointMiss` from `export_cli_assemble_3mf` through
the existing `direct_stl::ground::point_miss_failure` helper, matching the
non-assembled export, info, STL export, and slicing routes. Other core export
errors keep the existing project-export mapping.

## Verification

Parity tests run Native and Ares on a point outside every face for
`--assemble --ground-face-point --export-3mf`, plain
`--ground-face-point --export-3mf`, `--info`, `--export-stl`, and
`--assemble --info`, comparing exit status, stdout, stderr, and output files.
