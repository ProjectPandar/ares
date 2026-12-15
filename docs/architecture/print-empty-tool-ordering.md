# Empty prints before first-layer collection

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
checks the whole print in `Print::process` before it collects object layers.
Paths below are relative to `src/libslic3r/` unless otherwise stated.

## Order of the checks

1. `PrintObjectSlice.cpp:958–959` rejects an object with no sliced layers.
2. `Print.cpp:3598–3628` plans an active belt purge prism for nonsequential
   printing, otherwise handles a requested wipe tower, otherwise checks
   the ordinary nonsequential tool ordering. The tower request is decisive
   even if the resulting plan has no tower layers (`Print.cpp:5189–5206,
   5241–5255`). The belt planner keeps its own check (`BeltPurge.cpp:48–61,
   146–169`).
3. In the ordinary branch, an empty ordering or an invalid last tool
   throws a single `SlicingError`. `GCode/ToolOrdering.hpp:303,319` and
   `GCode/ToolOrdering.cpp:1247–1260` use the last extruder of the last
   nonempty layer and leave the sentinel in place if no layer has tools.
4. Only then does `Print.cpp:3662` collect layers. A missing first extrusion
   on one object can still produce the named aggregate error, subject to
   the belt exemption (`GCode.cpp:2383–2401,2492–2526`).

## Rust boundary and verification

At the scheduling step in `ares-core/src/project_slice/gcode_emit/layers/`,
use the completed `ToolOrdering::last_extruder`, the existing tower request
predicate and the print sequence. Keep prism selection and purging in the
belt planner. Carry the active plate and print settings in
`SliceError::Slicing`. The existing CLI mapping sends the empty-print text
to stderr and the generic −100 reason to the Linux report
(`src/OrcaSlicer.cpp:240,7274–7285`). Keep first-layer aggregation,
placement, log records and other exit families unchanged.

Compare live CLI runs of the tracked meter and tiny STL meshes with stock
profiles. Cover repeated empty objects, a printable sibling, by-object
printing, a smooth timelapse tower and an earlier no-layer rejection.
Check both streams, process status, output inventory and all stable report
bytes. Normalize elapsed times only.
