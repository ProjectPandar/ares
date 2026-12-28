# Flush matrix rebuild with a short `nozzle_volume_type`

## Upstream observation

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) rebuilds the
flush matrix in `OrcaSlicer.cpp:3966-3978`. It assigns the raw
`nozzle_volume_type` vector to `volume_types` and then reads
`volume_types[eidx]` for every extruder without checking the vector length.
With two extruders and one stored `nozzle_volume_type` value (as in
`filament-group-flush-mechanisms/h2c_auto_flush_h2c_thirteen_defined_xy.3mf`),
head 0 reads the stored value while head 1 reads past the end of the vector.
The resulting `NozzleVolumeType` selects a different `nozzle_flush_dataset`
entry for head 1. The matrix values in Native output change when the stored
vector is extended from one Standard entry to two Standard entries even though
head 1's logical value is unchanged, confirming the out-of-bounds read.

## Ares boundary

`crates/ares-core/src/project_slice/gcode_emit/tool_ordering/filament_group/context.rs`
bounds the volume-type lookup and falls back to `Standard` for missing heads
(matching the first entry when it is Standard). Ares therefore computes head 1's
matrix from the Standard dataset while Native's head 1 reads unspecified memory.
Do not port the out-of-bounds read. This is the only remaining difference on
matrix row 840 (`h2c_auto_flush_h2c_thirteen_defined_xy`); its G-code time and
valve purge differences follow from the differing head-1 matrix block.

## Verification

Native output remains deterministic under `MALLOC_PERTURB_`, but varies with
the length/content of `nozzle_volume_type` and can segfault for some values
(`Hybrid` single-entry). Ares stays bounded and deterministic. This row is
documented as an upstream undefined-behavior divergence, not a parity target.
