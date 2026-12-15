# Machine preheating in direct slices with loaded presets

## Observable behavior

The stock Bambu Lab H2D 0.4 nozzle machine sets `enable_pre_heating` to
`1` (`resources/profiles/BBL/machine/Bambu Lab H2D 0.4 nozzle.json`,
line 40 in OrcaSlicer v2.5.0). The stock 0.20mm Standard process and
Bambu PLA Basic filament leave this machine setting in effect. The
resolved runtime value and the serialized setting must agree.

`src/libslic3r/GCode.cpp` lines 4405–4411 and 4844–4848 emit the
`MACHINE_START_GCODE_END` and `MACHINE_END_GCODE_START` comments when
preheating is enabled. They delimit the interval used for filament
usage. `GCode/GCodeProcessor.cpp` lines 4552–4558 and 6968–6980 exclude
end-script `M400` delays from print time after the second marker. The
result affects the duration header and `M73` progress throughout the file.

## Resolution

Carry the machine value into the typed G-code settings when composing
loaded presets. Keep explicit overrides and the default false value for
printers without the option. The existing marker writers in
`project_slice/gcode_emit/machine.rs` and `finish.rs` and the time
estimator consume this setting without any machine-name special case.

## CLI comparisons

Use the stock machine, process and filament lists with `--slice 0` and
`--outputdir out`. Exercise 33 single STL cases and two ordered pairs of
STLs, including repaired meshes, bridges and disjoint objects. Require
success, `out/result.json` with return code zero, and a nonempty
`out/plate_1.gcode`. Compare the entire ordered G-code to Native after
removing only the generator signature. Require both machine markers and
compare the reports except for wall-clock measurements. Retain the
original preset documents, including inheritance.
