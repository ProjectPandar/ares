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

The result also carries the post-export preview fields used by the other
`_update_slice_error_status` messages (`GLCanvas3D.cpp:7435-7442`):
`toolpath_outside` (`GCodeViewer.cpp:1677-1690`), `tool_height_outside`
(`GLCanvas3D.cpp:12324-12327`) and `filament_printable_conflict`
(`GCode.cpp:3011-3021`). The GUI session route keeps the retained G-code on a
non-zero check result (`allow_toolpath_outside` only suppresses the CLI
rejection), while the CLI route still returns
`SliceError::ToolpathOutsidePrintableArea`. The wasm `SliceOutput` exposes
the check result as JSON `gcodeCheckResult`; the app's `SliceResult` carries
it to the preview.

## Web notices and admission

`SliceCheckNotice` renders the original `GLCanvas3D` warning texts next to
`SliceConflictNotice`:

- bit 0: `Filament(s) N is/are placed in the E, but the generated G-code
  path exceeds the printable range of the E.` per extruder entry; Bambu
  printers name the extruder `left nozzle` / `right nozzle`
  (`extruder_name_list`), other vendors use `Tool E`; singular/plural by the
  number of entries (a filament used by two objects contributes two entries
  and is repeated in the list);
- bit 1: the corresponding printable-height text, with
  `Open wiki for more information.` after it; every vendor names the nozzle
  `left nozzle` / `right nozzle`, and singular/plural is by the number of
  distinct filaments, not entries;
- `toolpathOutside`: `A G-code path goes beyond plate boundaries.`
  (`EWarning::ToolpathOutside`, `GLCanvas3D.cpp:12331-12334`);
- `toolHeightOutside`: `A G-code path goes beyond the max print height.`
  (`EWarning::ToolHeightOutside`, `GLCanvas3D.cpp:12325-12328`);
- `filamentPrintableConflict`: `Filament(s) N ... cannot be printed directly
  on the surface of this plate.` with the original trailing space after each
  filament number (`EWarning::FilamentUnPrintableOnFirstLayer`,
  `GLCanvas3D.cpp:12526-12538`);
- bit 11: no warning text in the original window; it still blocks printing.

`PartPlate::is_slice_result_ready_for_print` (`PartPlate.hpp:669-684`) is
mirrored by `sliceReadyForPrint`: any non-zero `errorCode` or a non-empty
`filamentPrintableConflict` disables Print plate and Send to Printer
(`MainFrame.cpp:2572ff`), while Export G-code remains enabled because
`m_slice_result_valid` stays true. The send dialog also blocks submission
through `sendBlocker` and `sendPlate`.

## Post-slice warning conditions

- `ToolHeightOutside`: `has_data() && !is_machine_frame_transform_active()
  && get_layers_zs()[max_z_layer] - get_max_print_height() >= 1e-6`
  (`GLCanvas3D.cpp:12325-12328`). Non-belt layer Z comes from the preview's
  extrusion layer values; belt layer Z comes from `;Z:` print Z
  (`GCodeViewer.cpp:1633-1645`). Belt printers with an active post-gcode
  machine-frame transform suppress the warning.
- `ToolpathOutside`: `has_data() && !is_contained_in_bed() &&
  get_max_print_height() - get_layers_zs()[max_z_layer] >= 1e-6`
  (`GLCanvas3D.cpp:12331-12334`). Non-belt containment is
  `BuildVolume::all_paths_inside` (`BuildVolume.cpp:532-580`) over valid
  extrusion moves (`type == Extrude`, role != Custom, width/height != 0)
  with `BedEpsilon = 3e-4` for Rectangle/Circle and the exact bed convex hull
  for Convex/Custom; Rectangle/Circle treat `printable_height == 0` as
  unbounded. Belt printers compare the back-transformed path bounding box
  against the bed bounding box offset by 1 mm (`GCodeViewer.cpp:1677-1690`).
- `FilamentUnPrintableOnFirstLayer`: the G-code result records the first-layer
  extruder ids and the selected bed's first-layer temperature key
  (`GCode.cpp:3011-3021`); an empty temperature (`0`) is a conflict. The web
  message is shown and print admission is blocked even though
  `gcode_check_result.error_code` is zero.

Witness fixtures (generated from `tests/parity/config-float-header/class.3mf`
in the browser E2E suite):

| Warning | Change | Expected |
| --- | --- | --- |
| ToolpathOutside | move object 1 to x=6,y=6 (skirt 1.4 mm outside, < 2 mm check tolerance) | slice completes, `errorCode == 0`, plate-boundary warning |
| ToolHeightOutside | `printable_height=9.99995` (last layer 10.0, inside the validation tolerance 1e-4 but above the 1e-6 warning threshold) | slice completes, max-height warning |
| FilamentUnPrintableOnFirstLayer | `cool_plate_temp_initial_layer=["0","60"]`, both objects on filament 1 | slice completes, filament 1 warning, Print plate disabled |

The saved-project fixture (`tests/parity/cli-saved-unsliced-overrides/saved.3mf`)
also triggers `ToolpathOutside` and bit 2 because its retained skirt extends
outside the plate boundary.

## Deferred slice: error object marking and wiki links

The original also marks the objects named by the error and treats two warning
texts as links. That is a separate slice; it needs:

- `slice_error` and `selected` on the matching `GLVolume`s
  (`GLCanvas3D.cpp:12426-12442` for area errors, `:12473-12501` for height
  errors). The core result already carries `object_label_id` per
  `(filament, object)` entry; the web scene exposes each instance's
  `[object_id, instance_id, loaded_label_id]` identity (`SceneInstance.id`),
  so the slice needs to map `object_label_id` to matching instances, add a
  per-volume `slice_error` state to `SceneObject`/the viewport, and select
  those objects when the error appears, clearing both on the next slice or
  scene reload. `sliceCheck` itself has no scene access today.
- clickable wiki actions for `Open wiki for more information.` (height
  warning) and `Click Wiki for help.` (PLA/PETG mixture warning). Today
  `SliceCheckNotice` renders plain text `<p>` lines; the slice needs
  structured notification lines with link targets (localized Bambu wiki URL
  for PLA/PETG; the height warning link target must be confirmed from
  `NotificationManager`/the help URL), an external-open handler, and a
  hyperlink/button affordance instead of plain text.
