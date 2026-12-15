# Mixed filament records in sliced 3MF exports

OrcaSlicer v2.5.0 (`40ecc66f7`) preserves the virtual slots used on
layers before replacing them with physical tools. A configured mixed
slot can be absent from every layer. Two used mixed slots can share the
same physical components.

## Source and destination

- `src/libslic3r/GCode/ToolOrdering.cpp:2255–2274` takes the sorted set
  of zero-based layer extruders flagged by `filament_is_mixed` before
  component expansion. Capture these IDs in `ares-core` at the start of
  mixed resolution in `project_slice/gcode_emit/tool_ordering`.
- `Print.cpp:3785–3793,3805–3814` takes the union across sorted object
  orderings for sequential printing or the plate ordering otherwise.
  `GCode.cpp:5031` copies the IDs into the processor result. In the Rust
  slice path, `gcode_emit/archive.rs` has the schedule before emission.
  Pass the resulting plate records through `ArchivePlate` to `SlicedArchive`.
- `src/slic3r/GUI/PartPlate.cpp:8499–8522` reads the result list, falling
  back to Print if empty. With Print and used slots present, each ID gains
  one and gets `filament_type`, `filament_colour` and
  `filament_mixed_components` at its original index. Missing entries stay
  empty. The component string retains its original order and delimiter.
- `src/libslic3r/Format/bbs_3mf.cpp:8930–8943` writes `<mixed_filament>`
  lines in that order after physical filaments and before warnings. Extend
  `project/export/xml/slice_info.rs` at that position. An empty set emits
  no lines. Keep physical statistics, tool selection, plate vectors,
  nozzle groups, warnings and timing unchanged.

## Evidence

In both parity lanes, Native saves each tracked project and both engines
slice that same archive. Compare stable reports and ordered records in
`Metadata/slice_info.config`, including the position relative to adjacent
records. Exercise alternating components, two split slots, sequential
objects, an active slot with automatic grouping, and two configured but
unused controls. Run the sliced export cohort to check existing cases.
