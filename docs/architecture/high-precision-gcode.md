# High-precision G-code writer

Port the writer behavior of `high_precision_gcode` from OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). Source paths below are relative
to `src/libslic3r/`. `PrintConfig.cpp:4726–4737` defines the process option,
which defaults to false. Ares already parses it as
`ProcessGCodeSourceOptions::high_precision_gcode` in
`crates/ares-core/src/options/process_options/gcode_source.rs` but does not use
it for motion emission.

## Writer behavior

| Upstream | Behavior to port |
| --- | --- |
| `GCodeWriter.hpp:318–429`; `GCodeWriter.cpp:1683–1724` | The `GCodeFormatter` used by G1/G2/G3 writes X/Y/Z/I/J at up to four fractional digits instead of three and E at up to six instead of five. F stays at three, including F-only moves (`GCodeWriter.cpp:852–870`). Round the scaled value half away from zero; keep the compact decimal spelling without padding, leading zero before a nonzero fraction, or negative zero. |
| `GCodeWriter.hpp:192–197`; `GCode.cpp:9011–9040` | Effective precision is the configured bit unless the writer is forced to standard. Scope that override to `extrude_support`, restoring the previous setting on exit; support ironing is not forced to standard. It applies to calls made within the scope, not just lines tagged as support. |
| `GCodeWriter.cpp:873–895,980–1139,1156–1274,1541–1548` | XY travel uses effective precision. The actual XYZ/Z travel and lift branches use the configured bit even inside support emission, including XY-only submoves built by those branches, remapped axes, and normal, sloped and spiral lift/unlift output. The branch that delegates to `travel_to_xy` instead follows effective precision. Select by writer branch, not by whether the final line contains Z. Preserve travel and lift planning. |
| `GCodeWriter.cpp:1296–1454`; `GCode.cpp:10058–10171` | Linear XY/XYZ and fitted arc extrusion use effective precision, including I/J for arcs. Preserve arc admission, fitting, and remap/fallback geometry. The XYZ writer compares quantized old and new logical Z at effective precision to decide whether to omit Z, retaining the remap exception. |
| `GCode.cpp:9386–9399,10197–10229,10283–10316,11668–11680` | Contour entry/reset compares Z at configured precision. The variable-speed extrusion path uses effective precision for `point_to_gcode_quantized` before measuring segments and deciding whether to skip a collapsed segment; do not apply that quantization to all geometry or replace geometric tolerances. |
| `Extruder.cpp:70–84`; `Extruder.hpp:17–28,44–48,112–113`; `GCodeWriter.cpp:1316–1327,1403–1410,1437–1453,1457–1536`; `GCode.cpp:729–742,10840–10864` | Every numeric E emission from the writer, including explicit retract/unretract and path wipe while retracting, follows effective precision. For high-precision relative E only, quantize `E + extra + carry` and retain the difference for the next such emission. Carry belongs to the filament extruder even when the nozzle shares its E position. Standard and absolute E neither consume nor change carry; ordinary E-position reset does not clear it. Keep raw E and accounting separate from the emitted number. Firmware retraction commands and moves without E do not consume carry. |

## Ares destination

Use the existing port under `crates/ares-core/src/project_slice/gcode_emit/motion/`:

- Resolve the existing process bit in `options/build/fields/assemble.rs` into
  `MotionOptions`. Keep the scoped writer override in `EmitState` and apply it
  in `support.rs` around support emission, including the travel/retraction it
  invokes. Leave public interfaces and preset schemas unchanged.
- Extend `format.rs`'s fixed-number writer and use the same precision selection
  for its matching quantization. Keep feedrate formatting separate from the
  configurable axes. Replace the fixed motion precision and comparisons at the
  owning calls in `extrusion.rs`, `path/constant.rs`, `path/variable.rs`,
  `path/start_travel/`, `travel/` and `belt_writer.rs`; do not rewrite emitted
  text or change unrelated uses of the fixed formatter.
- Route the E-to-emit calculation through `extruder_state.rs` and
  `extruder_registry.rs` and consume it from linear/arc extrusion and the
  explicit retraction, unretraction and wipe writers.

The separate wipe-tower writer retains its own formatting
(`GCode/WipeTower.cpp:1596–1621`, `GCode/WipeTower2.cpp:958–984`); a nozzle's
wipe during retraction is not a tower move. Do not reformat custom G-code.
This slice includes formatting of arcs and spiral lifts already emitted by the
writer. It defers changes to the downstream rewriters: spiral-vase Z ramps,
XY smoothing and transition E (`GCode/SpiralVase.cpp:136–195`); fan-timing
move splits (`GCode/FanMover.hpp:75,97`, `GCode/FanMover.cpp:95–223`); and
pressure-equalizer move rewrites (`GCode/PressureEqualizer.cpp:46,948–973`).
Those use the same digit counts but have separate roles and rounding rules;
this slice makes no whole-file parity claim when those rewrites are active.

## Public-output tests

Use a small stock-profile project, starting from the single-tool Ender-3
stock control in `tests/parity/deferred-lift-epsilon/` (relative E, normal lift,
arc fitting and spiral vase off). Keep an unmodified standard-precision
control. Derive a project with only `high_precision_gcode = 1`, and a
high-precision Z-hop contrast with a fourth fractional digit in the lift
height (for example `0.4004` mm instead of `0.4`). Select geometry that
actually reaches fourth-digit XY, sixth-digit E, and the altered lift Z in
Native motion, not only in the config footer; assert those witnesses before
comparison. Check the contrast's lifted move and return to layer Z.

Run the public project slicing API and CLI through the existing `orca_parity`
`native_stream_case` comparison in both official and seeded v2.5.0 lanes.
Use the canonical ordered whole-G-code comparator (generator line only),
with no numeric tolerance, stripped motion, or committed Native output.
Record a failing Native/Ares comparison for the opt-in project before changing
the writer. The stock control and both opt-in projects must then match their
own Native output in each lane.
