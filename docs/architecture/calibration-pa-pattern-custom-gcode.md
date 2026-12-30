# Calibration PA pattern custom G-code extruder

The pressure-advance calibration mode is GUI-only: Native CLI has no flag
to request a calibration and no 3MF field carries `CalibMode` or
`Calib_Params`. Its saved project still reaches the CLI: the shipped
`resources/calib/pressure_advance/pa_pattern.3mf` stores the pattern G-code
in `Metadata/custom_gcode_per_layer.xml` as four `Custom` entries whose
`extruder` attribute is `-858993460`. Native parses and slices it; Ares
rejected the XML during load. This slice ports the signed `int` storage
and its consumers.

## Upstream boundary

Upstream is OrcaSlicer v2.5.0, `40ecc66f7`. Citations give exact lines.

| Upstream | What | Ares destination |
|---|---|---|
| `calib.hpp:23-39` `CalibMode`, `:41-58` `Calib_Params`; `Print.hpp:1348-1351`, `:1588` `m_calib_params`; `Print.cpp:661-663` `set_calib_params` | Calibration mode and parameters are in-memory GUI state. The only installer is `CalibUtils.cpp:1686` in `process_and_store_3mf`; no 3MF writer or CLI switch serializes them (`bbs_3mf.cpp:9079-9132` writes only `custom_gcode_per_layer.xml`). Native CLI cannot request a calibration, and a saved calibration project carries only its geometry and custom G-code | no port: no Native-backed CLI/3MF input reaches the `GCode.cpp` calibration hooks (`:3431-3444`, `:3892-3903`, `:4068`, `:4249-4251`, `:4593-4618`, `:6525`, `:6766-6815`) |
| `calib.hpp:203-398` `CalibPressureAdvance*`; `calib.cpp:30`, `:486`, `:621`, `:650-824` `CalibPressureAdvancePattern::generate_custom_gcodes`; `CalibUtils.cpp:891` | The GUI builds the pattern and its per-layer `CustomGCode::Item`s (`calib.cpp:697-701`, `:813-817`). The `Custom` items never set `extruder`, and saving writes that indeterminate `int` verbatim (`bbs_3mf.cpp:9097`) | `crates/ares-core/src/calibration/pa_pattern*.rs` and `plater/calibration/pa_pattern.rs` port the generator and preparation; the saved output remains the witness fixture `tests/parity/calibration-pa-pattern/pa_pattern.3mf` |
| `Plater.cpp:17142-17175` `_calib_pa_pattern_gen_gcode`, `:20922-20924` regeneration before slicing | Before each later slice the pattern's custom G-code is regenerated from `preset_bundle->full_config()`, `is_bbl_vendor()`, each current-plate object (with its object/volume config) and the current plate origin, then merged per layer into `model().plates_custom_gcodes[curr_plate_index]` | `crates/ares-core/src/project/domain/pressure_advance_pattern.rs` + `crates/ares-core/src/plater/slice.rs`: the session slice refreshes the pattern custom G-code from the composed request config and object overrides, passes it to the slice, and stores it back on the session project |
| `CustomGCode.hpp:27-46` (`:42` `int extruder`); `CustomGCode.cpp:26-31` (`:28` `j.at("extruder").get_to(extruder)`); `CustomGCode.cpp:82-99` (`:94` `item.extruder > 1`) | `extruder` is a signed C++ `int` in JSON, XML and mode inference | `CustomGCodeItem.extruder: i32` in `gcode_processor.rs`; `project/plate_custom_gcodes.rs` loader accepts any `i32` and keeps the signed mode check; `project/plate_custom_gcodes/json.rs` accepts the signed 32-bit range |
| `bbs_3mf.cpp:3414-3468` (`:3444` `tree.get<int>("<xmlattr>.extruder")`, `:3465` item) and `:9093-9099` (`:9097` save) | XML loader stores the `int` as parsed; writer emits it as an integer | `project/plate_custom_gcodes.rs` extractor, `plate_custom_gcodes/save.rs`, `project/export/sliced/custom_gcodes.rs` |
| `CustomGCode.cpp:103-113` `custom_tool_changes` (`:109` assert, `:110` `size_t` cast); `Print.cpp:786-795` `append_tool_change_extruders` (`:792-793`); `PartPlate.cpp:3216-3217` (`:3388-3389`, `:3459-3460`) | ToolChange ids compare signed against the filament count and wrap to 32-bit unsigned when converted to 0-based selectors | `project_slice/gcode_emit/tool_ordering/custom_gcodes.rs` `multi_as_single_switches`; `project/effective_config/shrinkage.rs`, `project/effective_config/usage.rs`, `project_slice/state/manual_filament.rs`, `print/validate/estimated_tower.rs`, `plater/plate_list/extruders.rs` |
| `ToolOrdering.cpp:3312-3320` (`:3317`) | ColorChange applies when signed `extruder <= int(num_filaments)` and `extruder_printing_above[unsigned(extruder - 1)]` | `project_slice/gcode_emit/tool_ordering/custom_gcodes.rs` |
| `GCode.cpp:5697-5730` `emit_custom_gcode_per_print_z` | `extruder` is read only for `ColorChange` (`:5721-5722`); `Custom`, `PausePrint` and `Template` emit `extra`/template regardless | `project_slice/gcode_emit/layers/custom_gcode.rs` unchanged |
| Other `calib.cpp` generators (temperature tower, retraction, max volumetric speed, VFA, flow rate, input shaping, cornering) | GUI-only `Plater::calib_*` workflows. The shipped calibration resources are geometry-only, or fail Native slicing (for example `flowrate-test-pass1.3mf` reports `Relative extruder addressing requires resetting the extruder position at each layer`) | deferred: no CLI/3MF calibration state reaches them |

## Included and deferred

**Included:**
- `CustomGCodeItem.extruder` is signed `i32`, matching upstream `int`, in
  XML load/save, JSON load, sliced 3MF export, slot remapping, used-filament
  collection, shrinkage compensation, plate extruder lists, estimated
  wipe-tower slots, and custom G-code ordering.
- Loading and slicing `pa_pattern.3mf` matches Native byte for byte (apart
  from the generator timestamp), including the four `;CUSTOM_GCODE` entries
  and their `M900` payload lines.

**Slicing-only refusal for upstream UB:**
- Loading, `--info`, and exports accept every signed `extruder` value and
  any raw custom G-code type integer; the original type number is preserved
  for re-export.
- Only slicing the selected plate refuses with
  `SliceError::UnsupportedProjectFeature`: a `ToolChange` with
  `extruder < 1` (`Print.cpp:786-795`, `CustomGCode.cpp:103-113`) and a
  `ColorChange` with `extruder < 1` when the plate mode is not
  `SingleExtruder` (`ToolOrdering.cpp:3317` short-circuits for
  `SingleExtruder`).
- `Custom` items keep any signed `extruder` value, matching the defined
  upstream ignore path (`CustomGCode.cpp:82-85`, `GCode.cpp:5721-5722`).

**Deferred (no Native-backed CLI/3MF input):**
- `CalibMode`/`Calib_Params` plumbing and all `GCode.cpp` calibration hooks.
- GUI calibration model generators (`Plater::calib_*`, `CalibUtils.cpp`);
  the saved pressure-advance pattern project is the witness.
- Flow-rate top-infill special order
  (`calib_flowrate_topinfill_special_order`) is specified separately in
  `calibration-flowrate-special-order.md`.
