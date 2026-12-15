# Hybrid nozzle lookups during saved project export

## Native behavior

OrcaSlicer 2.5.0 stores Hybrid as nozzle volume 2
(`src/libslic3r/PrintConfig.hpp:613–630`). A Hybrid head can host several
volumes. When a lookup asks for a physical variant string for Hybrid itself,
`get_extruder_variant_string` returns an empty string and logs an error
(`PrintConfig.cpp:777–795,833–837`). Each such lookup writes one line.

```text
get_extruder_variant_string, unsupported NozzleVolumeType=2
```

`OrcaSlicer.cpp:1824–1846` visits the original nozzle diameters before
retained preset resolution. The volume comes from the same index in the
saved vector with the first value as the fallback for a short, nonempty
vector (`Config.hpp:676–682`). An absent option means Standard.

Export uses the published nozzle group for each filament. The following
lookups can report Hybrid again after the output directory is ready.

- `GCode.cpp:4129,5067–5087,10921–10934` and `Print.cpp:5124–5184`
  cache the filament and nozzle indices separately. Placeholder setup
  requests each filament column. Extrusion requests the nozzle column.
- `GCode/CoolingBuffer.cpp:760–769,895–919` requests the uncached filament
  column when applying cooling at layer entry and on a change of tool.
- `GCode/GCodeProcessor.cpp:7278–7292,7387–7405,7511,7757–7769` selects
  the active nozzle's machine slot on a filament change. An unchanged
  selection leaves the slot alone.

## Rust boundary

Keep original project counts in `ares-core` alongside `UpwardMachineSource`.
Use the grouped assignments from `project_slice/gcode_emit/tool_ordering`
for export. Tie events to the generator, cooling and processor lookups and
preserve their order relative to tool errors. The existing slice callback
carries these events to `ares-cli`, where `DiagnosticLog::error` owns file
creation, redirection and filtering. Preserve the current variant mapping,
G-code, settings, reports and exit codes. Dynamic index normalization
(`PrintConfig.cpp:10860–10863`), other volume values, unchecked short-vector
reads, raw model imports and GUI behavior are outside this change.

## Verification

Use live Native saves of the automatic and manual Hybrid projects and their
controls. Check full logs on both plate selectors, multiple heads, vendor
ordering, redirection and suppression. Vary the layer count and insert tool
errors around the layers. Check the refresh record on settings and 3MF
exports. Keep independent selector, timing and thumbnail differences visible
in the artifacts. Compare stable slice reports and ordered G-code on the
matching witnesses and check that the diagnostic change preserves outputs.
