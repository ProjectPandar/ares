# Hidden G-code flavours in the GUI session

## Route

`PrintConfig.cpp:4674-4693` lists only `marlin`, `marlin2`, `klipper`,
`reprapfirmware`, and `repetier` as `gcode_flavor` enum values. The other
eight (`reprap`, `teacup`, `makerware`, `sailfish`, `mach3`, `machinekit`,
`smoothie`, `no-extrusion`) are accepted by `ConfigOptionEnum` deserialization
(`Config.hpp:238-252`) but rejected by `DynamicPrintConfig::validate`
(`PrintConfig.cpp:12564-12566`, `Config.hpp:2621-2625`). The CLI validates the
loaded config and exits with `-18`; the official 2.5.5 binary matches that CLI
behaviour.

The GUI keeps the project. `Plater.cpp:9462-9498` calls `config.validate()`
after applying the 3MF config over the defaults, records every invalid value,
and shows the non-modal "Invalid values found in the 3MF" notification; it
never replaces the option. The Ares web session performs the same import
(`web/app/src/state/importSession.ts`), exposes the warning through
`PlaterSession::invalid_values()`, and slices such a project through
`PlaterSession::load` + `slice_plater_plate` without the CLI
`validate_config` pass. A project must still list `gcode_flavor` in the
printer slot of `different_settings_to_system`; otherwise
`Preset::load_external_config` (`Preset.cpp:1070-1097`) restores the system
preset's value over the project value while opening it.

## Writer and processor gaps

Once the GUI session keeps one of the eight flavours, upstream emits
flavour-specific G-code that the Ares writer/processor did not yet match:

- `GCodeWriter::set_fan` (`GCodeWriter.cpp:1561-1597`): `M127`/`M126` on
  MakerWare and Sailfish, `M106 P<pwm>` on Mach3 and Machinekit, `M106 S0`
  for Teacup off, and the default `M106 S<pwm>` elsewhere. Used by the
  initial fan off (`GCode.cpp:4406`), end fan off (`GCode.cpp:4865`), the
  cooling buffer (`CoolingBuffer.cpp:883,1069,1093`), and FanMover
  (`FanMover.cpp:254-259`).
- `GCodeWriter::preamble` (`GCodeWriter.cpp:285-296`): MakerWare omits
  `G90`/`G21`; the relative-E block is emitted for the listed flavours,
  including Smoothie.
- `GCodeWriter::_retract` / `unretract` (`GCodeWriter.cpp:1513-1524`):
  MakerWare appends `M103 ; extruder off` after every retraction attempt;
  `M101 ; extruder on` is emitted before unretracting.
- `GCodeWriter::update_progress` (`GCodeWriter.cpp:775-791`): MakerWare and
  Sailfish write `M73 P<percent>` at each layer change (`GCode.cpp:8512`) and
  `M73 P100` at export end (`GCode.cpp:4915`), subject to `disable_m73`.
- `GCodeWriter::postamble` (`GCodeWriter.cpp:310-315`): Machinekit writes
  `M2 ; end of program`.
- `GCodeProcessor::process_M108` / `process_M135`
  (`GCodeProcessor.cpp:6882-6944`, `7279-7362`): Sailfish `M108 T<n>` and
  MakerWare `M135 T<n>` select tools exactly like `T<n>`, but only when the
  configured flavour is Sailfish or MakerWare respectively, and the raw-line
  `T` payload ignores a following `H` nozzle word.

## Tests

The reference G-code is exported by the official 2.5.5 window with
`gui-probe` (`--orca 2.5.5`) with `gcode_skip_config_block=1`: all eight
hidden flavours on the single-filament `merged-jerk-tolerance/equal-control`
project for the writer commands, and Sailfish/MakerWare on the two-filament
Ender-3 `bbl-layer-object-labels/non-bbl` project for `M108`/`M135` tool
changes. The fixture test loads the same project through `PlaterSession::load`,
checks the warning map, slices with `slice_plater_plate`, and compares the
whole exported G-code (only the generated-by banner normalised) against the
saved window G-code.
