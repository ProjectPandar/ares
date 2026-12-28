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
  (`GLCanvas3D.cpp:12325-12328`). `max_z_layer` is
  `get_layers_z_range().back()`, the last layer in print order, not the
  highest layer. A viewer layer's Z is the Z of its last non-custom extrusion
  (`libvgcode/src/Layers.cpp:27-51`). For belts, `m_belt_layer_zs` stores the
  `MoveVertex::print_z` of each printed layer from `;Z:`/`; Z_HEIGHT:`
  (`GCodeViewer.cpp:1633-1645`); it is used only when its length matches the
  viewer layer count and otherwise falls back to the viewer layers. Belt
  printers with an active post-gcode machine-frame transform suppress the
  warning.
- `ToolpathOutside`: `has_data() && !is_contained_in_bed() &&
  get_max_print_height() - get_layers_zs()[max_z_layer] >= 1e-6`
  (`GLCanvas3D.cpp:12331-12334`). Non-belt containment is
  `BuildVolume::all_paths_inside` (`BuildVolume.cpp:532-580`) over valid
  extrusion moves (`type == Extrude`, role != Custom, width/height != 0)
  with `BedEpsilon = 3e-4` for Rectangle/Circle and the exact bed convex hull
  for Convex/Custom; Rectangle/Circle treat `printable_height == 0` as
  unbounded. For Circle the epsilon is added after unscaling the radius
  (`unscaled(radius) + epsilon`, `BuildVolume.cpp:553-556`). Belt printers
  use the designed view: `BeltTransformPipeline::build_gcode_back_transform`
  (`BeltTransform.cpp:48-79`), minus `belt_z_origin` from G92 Z, then anchored
  by the minimum corner to the upright model-instance bounding box
  (`GCodeViewer.cpp:1424-1518`); the transformed path extrusion bounding box
  (including path-start vertices) is compared against the bed bounding box
  offset by 1 mm in X, Y and Z (`GCodeViewer.cpp:1677-1690`).
- `FilamentUnPrintableOnFirstLayer`: `m_initial_layer_extruders`
  (`GCode.cpp:3011-3021,8165-8170`) contains filaments that print object or
  support on the first layer (`layer.id() == 0 && bottom_z == 0`) of every
  object, including the first layer of every object in by-object printing.
  It does not come from scanning moves at `layer_id == 0`: tower-only priming
  or purging (Type 2 priming) is excluded. The selected bed's
  `*_plate_temp_initial_layer` temperatures are read for those filament ids;
  `0` is a conflict. The web message is shown and print admission is blocked
  even though `gcode_check_result.error_code` is zero.

Witness fixtures (Rust integration tests in
`crates/ares-core/tests/gcode_check_warnings.rs`, built from
`tests/parity/config-float-header/class.3mf`, `endpoint-contact.3mf` and
`ir3-v2-single-part.3mf`; the circle epsilon is checked directly in
`all_paths.rs`):

| Warning | Change | Expected |
| --- | --- | --- |
| by-object last layer | high object first, low 5 mm object last; `printable_height=9.99995`; low object's skirt outside | `toolHeightOutside=false`, `toolpathOutside=true` |
| by-object first-layer filaments | second object uses filament 2 whose bed temperature is 0 | conflict `[1]` |
| primed unused filament | filament 2 is only Type-2-primed at layer 1, used from z=5 | no filament conflict |
| long belt object | 100 mm Y object at y=300, belt angle 30°; slicing Y > 300 while last print Z < 250 | `toolpathOutside=false` |
| circle bed | point at radius 55.0002 on a radius-55 bed | inside (`BedEpsilon=3e-4`) |

The browser E2E suite contains the original `class.3mf` cases for the plate
boundary, max-height and first-layer warnings. The saved-project fixture
(`tests/parity/cli-saved-unsliced-overrides/saved.3mf`) also triggers
`ToolpathOutside` and bit 2 because its retained skirt extends outside the
plate boundary.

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
