# First extruder in sliced plate metadata

## Native behavior

OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` reads the plate's
print sequence and first extruder independently. `OrcaSlicer.cpp:7977–7992`
assigns `print->get_tool_ordering().first_extruder()` to the plate.
`libslic3r/Print.hpp:911,949,1291,1560–1561` shares that ordering with
the wipe tower. `GCode/ThumbnailData.cpp:28–43` serializes the value as
`first_extruder` in `Metadata/plate_N.json`.

`Print.cpp:3612–3627,5248–5255` builds the ordering for a requested wipe
tower even on a sequential plate. Without a tower, sequential printing
builds per-object orderings and leaves the plate tool unset (`-1`).
`GCode/ToolOrdering.cpp:476,1245–1253,1274–1283` takes the first tool on
the first nonempty layer. For Type2 priming it moves that tool to the end
of the priming list and uses the first primed tool. Tool IDs start at zero.

## Rust boundary

`ares-core` already computes this tool in
`project_slice/gcode_emit/tool_ordering/statistics.rs`. Carry it from the
schedule through `ArchivePlate` and `SlicedArchive` into
`project/export/xml/plate.rs`. Remove the saved single-slot projection
that loses the starting tool on multi-filament plates. Preserve the empty
plate ordering for sequential printing without a requested tower. Tower
geometry, nozzle diameter and changes to tool planning are out of scope.

## Verification

Use the Native CLI to resave tracked projects before slicing each save
with both executables. Compare the stable result reports and the complete
plate JSON for a two-tool plate, a three-component mixture and a single
tool. Check `first_extruder` on sequential and rotated tower plates, where
the tower entry has separate serialization behavior.
