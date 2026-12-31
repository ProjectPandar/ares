# Empty and unsuitable models in slice-export routes

## Upstream boundary

- `OrcaSlicer.cpp:6565-6572,7050`: the apply-stage print-volume gate rejects a
  plate with no printable instance as `CLI_NO_SUITABLE_OBJECTS` (`-50`, process
  exit `206`) and records plate index 1 in the result. When the active arrange
  ran without rotations, the message is the empty-volume-after-unrotated-arrange
  reason.
- `OrcaSlicer.cpp:7114-7134` and `export_3mf`'s sliced route: an error from the
  plate apply/process path is a plate failure with that exit code and report,
  including fresh AMF, DRC, and mixed-input slicing. It must not be converted
  into the generic 3MF project-export failure (`-13` / exit `243`).
- `OrcaSlicer.cpp:8398-8440`: `--export-stl` iterates the loaded model objects.
  An AMF object without a mesh has no volume and contributes no exported STL
  artifact; a 3MF object whose mesh is empty has a volume and writes an STL
  without triangles (84 bytes). Neither fails the command.

## Root cause

- `crates/ares-cli/src/export_3mf/errors.rs` gated the plate-error mapping for
  `EmptyVolumeAfterUnrotatedArrange` / `EmptyVolumeBeforeApply` on the STL or
  plain-3MF route flags. AMF/DRC `run_single_amf_sliced` and mixed
  `run_mixed_sliced` failures therefore fell through to the generic project
  export failure.
- `crates/ares-core/src/project_slice/cli_stl/arranged.rs`
  `placed_object_geometry` treated an object with no vertices/faces as
  `UnsupportedProjectFeature("arranged STL export placement")`, making
  `--export-stl` fail on an empty AMF instead of producing no artifact.

## Rust destination

- `export_3mf/errors.rs` / `export_3mf.rs` pass an explicit fresh sliced input
  flag covering `run_single_amf_sliced` and `run_mixed_sliced` (as well as STL
  and plain 3MF) so those errors use `slice_error_to_failure` at plate 1.
- `project_slice/cli_stl/arranged.rs` skips placements for objects without
  volumes; the arranged STL publisher then emits no file for that object.

## Included behavior

- `--slice 0 --export-3mf` and `--arrange 1 --slice 0 --export-3mf` on empty
  AMF, DRC, and mixed DRC + normal AMF return exit 206, `plate_index: 1`,
  return code `-50`, and the same stderr/result message as Native.
- `--export-stl` on an empty AMF exits 0 with the success result and no STL
  artifact, matching Native.

## Deferred behavior

- Other per-plate errors outside the fresh sliced routes keep their existing
  export mappings; no change to DRC or AMF geometry parsing.

- `--assemble` with an empty model (for example `nomesh.amf`) still creates the
  Native `Assembly` object with no volumes; the following slice reaches the
  print-volume gate and reports exit 206/-50 plate 1. The assemble path must
  not substitute `--assemble needs at least one input model` for a model with
  objects but zero volumes.
