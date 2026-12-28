# Assembled single-mesh `--info` has an empty source header

## Decision

Native `--assemble` creates a fresh `Assembly` object with an empty input
filename; `--info` therefore prints the header `[]` for a single OBJ or DRC
input after `--assemble` (`OrcaSlicer.cpp:4911-4936,6335-6340`). Without
`--assemble`, the same input prints `[x.obj]` / `[x.drc]`. STL already
behaved correctly because its merged path uses the object's source path.

Ares' single-mesh inspect path forced the input filename for OBJ/AMF/DRC even
when the ordered transform loop had assembled the object, producing
`[x.obj]` / `[x.drc]` instead of `[]`.

## Ares boundary

In `cli_info.rs`, when the single-mesh merged path runs and the ordered
transform list contains `Assemble`, pass no `single_source` override to
`merged_info_text`; the assembled object's empty `source_model_path` then
produces `[]`. Non-assembled single OBJ/AMF/DRC keeps the input filename
header.

## Verification

Parity tests compare Native and Ares stdout/stderr and files for
`--assemble --info` and plain `--info` on a single OBJ and DRC, with STL as
the control.
