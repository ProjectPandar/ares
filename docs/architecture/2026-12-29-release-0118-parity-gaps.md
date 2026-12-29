# OrcaSlicer v2.5.5 release gap repairs (0.1.118)

Target: OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`). This slice closes five
places where the 2.5.5 port did not match the tagged source: decimal number words shared by
the OBJ/MTL, plate and configuration readers, automatic brim object speed lookup, the plate
`skirt_start_angle` reader, and two application-settings fields.

## Decimal number rules

v2.5.5 has two fast_float-based helpers in `LocalesUtils.cpp:86-120`:

- `string_to_double_decimal_point` (`:86-93`) returns `(value, consumed)` from
  `fast_float::from_chars` with the default decimal `general` format. It accepts optional `-`,
  decimal digits with a leading or trailing dot, an exponent, `inf`/`infinity`/`nan` (with an
  optional `nan(...)` payload), and returns the longest valid prefix. It does **not** skip leading
  whitespace, accept a leading `+`, or accept C hexadecimal floats (`0x...` parses as `0` with
  one byte consumed). A failed parse returns `0` with `consumed = 0`.
- `strtod_decimal_point` (`:108-120`) skips ASCII spaces/tabs and one leading `+` unless the next
  character is `-`, then calls `string_to_double_decimal_point`; on failure its end pointer is the
  original start, otherwise it points after the consumed prefix.
- `atof_decimal_point` (`:95-106`) is the same wrapper without an end pointer.

Callers in v2.5.5 and their Ares counterparts:

| Upstream caller | Ares state after this repair |
|---|---|
| `AppConfig.hpp:472` 3D-mouse numeric setting | No desktop 3D-mouse consumer in Ares; the CLI AppConfig only validates the preset folder. |
| `Format/SL1.cpp:352`, `Format/ZipperArchiveImport.cpp:139` SLA layer height | No SLA/Zipper importer in Ares. |
| `Format/bbs_3mf.cpp:767` slice-info nozzle diameter from a string | Ares carries `NozzleGroup.diameter`/`InitialFilaments.nozzle_diameters` as `f64`, no string conversion. |
| `Format/bbs_3mf.cpp:4672` plate `skirt_start_angle` | `project/plate_config.rs::parse_plate_skirt_start_angle` uses the shared decimal prefix parser. |
| `Format/bbs_3mf.cpp:4872` reading slice-info filament nozzle diameter | Ares does not read saved `slice_info.config` back; its archive is built from slicing. |
| `Format/objparser.cpp:49-658` OBJ/MTL numbers | `project/obj/number.rs`, `parser.rs`, `mtl.rs` use the shared parser through the `strtod_decimal_point` wrapper. |
| `GCode.cpp:289` nozzle-diameter placeholder | Ares uses typed `NozzleGroup.diameter` values, no string conversion. |
| `GCodeProcessor.cpp:848,850` `parse_number` float/double fallback for `HEIGHT:`/`WIDTH:` tags | `project_slice/gcode_emit/processor/moves/tags.rs` parses forced height/width with the shared parser and whole-token consumption. The `; tool` H/W caller at `:5011,5015` has no Ares counterpart. |
| `GCodeProcessor.cpp:1500` formatted M73 stop time strings | `processor/stop_times.rs` compares the same formatted strings and signs directly; formatted two-decimal strings are equivalent. |
| `GCodeProcessor.cpp:4200,4216` Simplify3D config comments | No Simplify3D config reader path in Ares. |
| `PresetBundle.cpp:8253` vendor-config validation mode nozzle check | Normal Ares CLI loading has no validation-mode path; `profiles/catalog/printer_admission.rs` only checks model/variant membership. |
| `PrintConfig.cpp:13939` bed-exclusion `parse_double_token` | `options/bed_exclusion.rs` uses the shared parser with whole-token consumption and the finite check. |
| `src/slic3r/GUI` callers (`Field`, `GLCanvas3D`, `Plater`, `Selection`, `GUI_ObjectList`, `MultiNozzleSync`, `SketchInlineEditor`) | No desktop GUI counterpart. |

`project/numeric.rs::parse_decimal_prefix_bytes` is the single implementation of the fast_float
`from_chars` decimal rule. `string_to_double_decimal_point`, `strtod_decimal_point` and
`atof_decimal_point` call it; OBJ/MTL, plate metadata, bed-exclusion tokens and processor
height/width tags route through those wrappers or it directly. The processor's `strtod_word`
from the reader value-lookup change (`GCodeReader.cpp:316-345`) is the C `strtod` rule and stays
separate: C `strtod` accepts hexadecimal floats, while `strtod_decimal_point` uses fast_float
which parses `0x...` as `0` with one byte consumed; the reader rule also treats an empty word as
`0` at a word boundary. `emit_helpers::parse_f64_fast` keeps its fast integer fast path for
`GCodeReader::has_value(string_view)` and falls back to the shared prefix parser, so the fast_float
decimal edge cases have one implementation.

## Automatic brim object speed

`Model.cpp:3480-3520` `Model::findMaxSpeed` initializes the speed table from the project/process
speeds (`Model.cpp:3230-3262` `setPrintSpeedTable`: inner wall, outer wall, sparse infill, solid
infill, top surface, support), reads the object's `inner_wall_speed`, `outer_wall_speed`,
`sparse_infill_speed`, `internal_solid_infill_speed`, `top_surface_speed` and `support_speed`
overrides, then resolves two small speeds after the base costs are final:

- `small_perimeter_speed` (object key) is a `float_or_percent_nullable` resolved against
  `externalPerimeterSpeedObj`; a value is absolute and a percent is `base * percent / 100`.
- `small_support_perimeter_speed` (object key) is resolved the same way against `supportSpeedObj`.

The global `printSpeedMap.smallPerimeterSpeed` and `smallSupportPerimeterSpeed` are never
assigned by `setPrintSpeedTable`, so only the object keys enter the maximum; part and height-range
edits are not in `ModelObject::config` and are not read. Ares
`project_slice/gcode_emit/brim/speed.rs::find_max_speed` now resolves both keys the same way
after the inner/outer/support overrides, keeping the nested `std::max` operand order (including
the `250` fallback). Automatic brim geometry with PLA and PETG then uses that maximum through the
existing material adhesion/thermal terms.

## Plate skirt angle

`Format/bbs_3mf.cpp:4668-4675` reads the plate metadata value with
`string_to_double_decimal_point(value, &parsed)`, accepts it only when `parsed > 0` and the value
is in `[-180, 180]`, applies it as the plate `skirt_start_angle`, and writes it back at
`Format/bbs_3mf.cpp:8498-8501` with the decimal point formatter. A leading `+` is therefore
ignored by v2.5.5 because fast_float takes no leading plus; a trailing suffix after a valid prefix
is accepted; leading whitespace, empty text, `180.0001` and non-numeric text are ignored.
`project/plate_config.rs::parse_plate_skirt_start_angle` now uses the shared prefix parser and
keeps the original leading-whitespace rejection and range check; `project/export/package.rs`
continues to write only a parsed plate value.

## Application settings

`AppConfig.cpp:961-975` reads `local_machines.*.model_code` and `local_machines.*.ca_file` as
strings. The checks run in that order (`model_code`, then `printer_agent_id`, then `access_code`,
then `ca_file` within each machine entry); a non-string value throws and `AppConfig::load`
(`:1004-1008`) rejects the whole configuration, so the CLI falls back to the default preset
folder. `crates/ares-cli/src/preset_sources/app_config.rs::local_machines_valid` now validates
both keys as strings in the same order.
