# Short vitrification vectors on sliced plates

In OrcaSlicer v2.5.0 (40ecc66f7), `src/libslic3r/GCode/GCodeProcessor.cpp:3196–3212`
reads `temperature_vitrification.get_at(i)` for each filament. A short
vector supplies its first element for an out-of-range index
(`Config.hpp:676–680`). The processor keeps the highest integer S from
M140 and M190 (6728–6742) and looks up the threshold for each filament
with recorded usage (8061–8067,8241–8271). If both values are nonzero
and the bed reaches the threshold, it emits one level-3 warning with
code `1000C001` before the other warnings. `Format/bbs_3mf.cpp:800,8941–8943`
preserves that order.

Apply the front-value rule in `Estimate::bed_temperature_too_high` in
`crates/ares-core/src/project_slice/gcode_emit/processor/estimate.rs`.
Keep the existing recorded-volume filter, temperature comparison and
warning writer. The change does not affect motion, timing or hardness.

Compare live Native resaves with a second filament at a shared 60 °C
threshold, a sequential plate with its own warning, and a plate with
the traditional timelapse pair following the bed warning.
