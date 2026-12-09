# Exhaust fan PWM vector in G-code templates

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) publishes `during_print_exhaust_fan_speed_num` as an integer vector in the base G-code template context (`GCode.cpp:4051–4056`). Each element is the corresponding configured percentage divided by `100.0`, multiplied by `255`, then cast to an integer. This floors the result over the supported percentage range. Publish every element in configured order, including zeros. The conversion runs regardless of the filtration and during-print switches.

The stock Bambu PLA Basic X1C profile indexes this vector by `current_extruder` in its filament start macro (`resources/profiles/BBL/filament/Bambu PLA Basic @BBL X1C.json:65`). The expression runs when the printer supports air filtration and the filament enables it. Native renders the macro at `GCode.cpp:4461`. Ares has the percent vector in `views.full.filament.print.during_print_exhaust_fan_speed`. Publish its derived integer vector in `crates/ares-core/src/project_slice/gcode_emit/placeholders.rs::base_config` alongside the other computed startup values.

## Verification

Use the single-slot X1C project from `tests/parity/adaptive-cubic-bodies/x1c-stock.3mf`. Enable filtration and exercise the saved stock macro at 0%, 37%, and 70%. Verify Native emits `M106 P3 S0`, `M106 P3 S94`, and `M106 P3 S178` respectively. Disable the separate During print command in these witnesses so the whole-file comparison exercises the derived vector in isolation. Keep the untouched filtration-off stock project and a corresponding 37% literal-PWM control. The literal changes only the template expression. Use both Official and Seeded and compare each complete ordered G-code stream under the established generator and vendor timestamp normalization.

Slice 2 will specify placement of the generated During print exhaust command at `GCode.cpp:4468–4485` independently.
