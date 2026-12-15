# Traditional timelapse warnings on sliced plates

The source is OrcaSlicer v2.5.0 (40ecc66f7), under `src/libslic3r`.

`GCode.hpp:911` starts each print with traditional timelapse supported.
`GCode.cpp:6703–6722,8193–8221` considers the traditional layer-end
insert only after earlier inserts and the farthest-point fallback. It
requires BBL or a nonempty template, no tower handling timelapse and
either a nonspiral i3 printer or multiple heads. In Traditional mode an
i3 printer, or a two-head printer with a selected filament on a head
other than the most-used one, clears support for the rest of the print.
`GCode.cpp:2998` publishes this independently of the warning bits.

`GCode/GCodeProcessor.cpp:8310–8320` appends two warnings when support
is false. Both have message `not_support_traditional_timelapse`.
Level 2 with code `10018003` comes first, then level 3 with `1000C003`
for compatibility. They follow the temperature and hardness checks and
precede the timelapse bits. `Format/bbs_3mf.cpp:800,8742–8748,8941–8943`
preserves result order. Only `not_generate_timelapse` changes the type.

Use the existing layer-end decision in
`crates/ares-core/src/project_slice/gcode_emit/emit_helpers.rs`. Retain
unsupported status in `motion/state.rs` and pass it through
`orchestration.rs` to `GCodeProcessorResult`. Emit both lines in
`project/export/xml/slice_info.rs`. Preserve G-code and existing warning
bits. Hardness and short vitrification vectors are separate producers.

Compare the ordered warning records after a live Native save. Exercise
the pair alone, a preceding bed warning, a supported two-head print
and a sequential print that retains its existing warnings.
