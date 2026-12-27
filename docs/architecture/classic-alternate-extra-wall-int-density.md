# Classic alternate extra wall truncates sparse density

`PerimeterGenerator::generate` truncates the sparse infill percentage into an
`int` before deciding on the alternating extra wall
(`OrcaSlicer/src/libslic3r/PerimeterGenerator.cpp:1545-1548`, repeated for the
Arachne path at `:2704-2706`): `int sparse_infill_density =
this->config->sparse_infill_density.value;` and then `sparse_infill_density >
0`. A 0.5 % `sparse_infill_density` truncates to `0`, so no extra wall is
emitted; 1 % and above still qualifies.

Ares `project_slice/perimeters/classic/preflight.rs` checks the fractional
`f64` (`region.sparse_infill_density.0 > 0.0`), so 0.5 % increments
`wall_loops` on odd layers and prints an extra inner wall. The condition must
use the truncated integer density (equivalent to `value >= 1.0` for the
normalized 0..100 range). Only classic/Arachne alternate-extra-wall output
with a sub-1 % sparse density changes.
