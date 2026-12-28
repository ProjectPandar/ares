# G-code check result and print admission

Status: Accepted slice specification.
Upstream pin: OrcaSlicer v2.5.0-beta `345efec64`.

## Result shape

`GCodeProcessorResult::gcode_check_result` (`GCodeProcessor.hpp:176-185`)
carries `error_code`, `print_area_error_infos` and
`print_height_error_infos`. The core result now carries the same fields:
bit 0 (`& 1`) multi-extruder printable area, bit 1 (`& 2`) multi-extruder
printable height, bit 2 (`& 4`) plate printable area, bit 3 (`& 8`) plate
printable height and bit 11 (`1 << 11`) printed mass over
`machine_max_printed_mass` (`GCode.cpp:3061-3072`). Area and height maps are
`extruder_id (0-based) -> [(filament_id (0-based), object_label_id)]`,
collected in the same per-object/per-filament groups as the original
`check_multi_extruder_gcode_valid` (`GCodeProcessor.cpp:2934-3120`).

The GUI session route keeps the retained G-code on a non-zero check result
(`allow_toolpath_outside` only suppresses the CLI rejection), while the CLI
route still returns `SliceError::ToolpathOutsidePrintableArea`. The wasm
`SliceOutput` exposes the check result as JSON `gcodeCheckResult`; the app's
`SliceResult` carries it to the preview.

## Web notices and admission

`SliceCheckNotice` renders the original `GLCanvas3D` warning texts next to
`SliceConflictNotice`:

- bit 0: `Filament(s) N is/are placed in the Tool E, but the generated G-code
  path exceeds the printable range of the Tool E.` per extruder entry;
- bit 1: the corresponding printable-height text, with
  `Open wiki for more information.` after it;
- bit 2: `A G-code path goes beyond plate boundaries.`;
- bit 3: `A G-code path goes beyond the max print height.`;
- bit 11: no warning text in the original window; it still blocks printing.

`PartPlate::is_slice_result_ready_for_print` (`PartPlate.hpp:669-684`) is
mirrored by `sliceReadyForPrint`: any non-zero `errorCode` disables Print
plate and Send to Printer (`MainFrame.cpp:2572ff`), while Export G-code
remains enabled because `m_slice_result_valid` stays true. The send dialog
also blocks submission through `sendBlocker` and `sendPlate`.
