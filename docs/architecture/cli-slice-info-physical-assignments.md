# Logical nozzles on physical filament records

OrcaSlicer v2.5.0 (40ecc66f7) stamps each physical filament in
`Metadata/slice_info.config` with its logical nozzle assignments.
Paths below start in `src/libslic3r` and `crates/ares-core/src`.

## Source and scope

- `GCode/ToolOrdering.cpp:1761–1880,1901–1916,3063–3111` publishes the
  grouping. `Print.cpp:3681–3720` retains the print-wide sequential
  result even when the configuration keeps its original manual map.
  `GCode.cpp:3037` passes it to the processor.
- `MultiNozzleUtils.cpp:142–156,390–415` resolves each in-range slot's
  nozzle IDs against the inventory. Static grouping uses the default
  map. `Format/bbs_3mf.cpp:743–785` takes sorted distinct group IDs,
  the minimum numeric matching diameter and the volume name (Hybrid
  for multiple distinct types). `utils.cpp:1784–1791` picks the closest
  supported diameter, keeping the first on ties.
- `Format/bbs_3mf.cpp:608–617,8721,8767–8777,8802–8807,8876–8928`
  writes comma-separated IDs. A positive plate map entry minus one
  gives the fallback head, otherwise zero. An empty plate map uses
  the export configuration. Missing assignments use that head and
  its configured volume. Missing head entries use the first value.
  If any maximum nozzle count exceeds one, a positive stamped
  diameter supplies the two-decimal value. Otherwise use the exact
  configured diameter on the fallback head.

## Rust boundary

Capture the published groups and assignments in `project_slice/gcode_emit/archive`
before orchestration moves the inventory. Pass them through `ArchivePlate`
and stamp the per-volume `FilamentInfo` records. Keep the head map as
integers through `project/export` until each XML writer serializes it.
Replace the constant group, first diameter and Standard volume in
`project/export/xml/slice_info.rs`. Preserve the physical record order,
amounts, support flags, mixed slots and plate JSON. The admitted CLI
path uses static grouping. Dynamic map production, nozzle list output,
warnings and timing stay separate.

Compare complete physical lines after live Native saves for the three-PLA
cluster, mixed-flow heads, different head diameters, a sequential assignment,
and a 0.5 mm single-head control.
