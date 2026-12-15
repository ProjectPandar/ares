# Used nozzles on a sliced plate

OrcaSlicer v2.5.0 (40ecc66f7) exports one nozzle record per used
logical group. Paths below start in `src/libslic3r`.

- `GCode/ToolOrdering.cpp:1761–1880,2903–2908,3103–3111` and
  `Print.cpp:3681–3716` retain the print-wide grouping. `GCode.cpp:3037`
  passes it to the processor. `Format/bbs_3mf.cpp:787–792` keeps the
  layered result for export. A static assignment still has this result.
- `MultiNozzleUtils.cpp:264–293,369–375,390–415` visits every grouped
  used filament and collects the in-range IDs in a sorted set. A used
  filament may have no volume record. The set also excludes configured
  but unused groups. `MultiNozzleUtils.cpp:858–866` serializes logical
  ID, one-based physical extruder, diameter and volume name in order.
- `Format/bbs_3mf.cpp:8767–8777,8881–8892,8945–8965` uses the exact
  default-float configuration diameter for an in-range extruder when
  every head has at most one nozzle. Otherwise retain the grouping
  diameter. A missing layered result uses distinct mapped heads in
  physical record order. A present empty result emits no entries.

In `crates/ares-core/src/project_slice/gcode_emit/archive/slice_info.rs`
use the retained assignments, grouped filament IDs and nozzle inventory
before the emitter takes the groups. Carry the used list through the
archive. Replace the fixed nozzle line in `project/export/xml/slice_info.rs`
after warnings and before layer lists. Preserve the physical records.
Device-side import, dynamic map generation, warnings and timing stay separate.

Compare ordered nozzle lines after live Native resaves. Include a head
with no measured volume, two groups on the same head, a sparse logical
ID, unequal head diameters, a sequential print and a 0.5 mm control.
