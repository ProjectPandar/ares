# Type1 tower filament accounting and change-script fixtures

## Scope

Stock multi-tool and dual-head Type1 prime-tower prints are compared after
their executed `change_filament_gcode` supplies parseable X and Y coordinates.
With that fixture precondition met, the tower entry approach, spiral lift,
M73 placement, and footer line order match the upstream reference across all
affected layouts. The remaining difference is which optional footer lines are
present on the gap-100 layout: Ares writes `; filament used [g]` and
`; filament cost`, while upstream omits both.

Upstream reference: OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Change-script precondition

`GCode.cpp:1521-1524` declares `Vec3f gcode_last_pos` without initialization
and reads it after `GCodeProcessor::get_last_position_from_gcode`
(`GCodeProcessor.cpp:4331-4393`) has parsed only the axis words present in the
change script. When a stock script moves only Y, or moves neither axis, the
perimeter-avoiding tower return depends on indeterminate memory. This boundary
is recorded in [the tower-return ARD](2026-10-30-tower-return-travel-uninitialized-read.md)
and its routes are not reproduced.

The parity tests repair the generated project configuration in memory before
slicing. Committed fixtures and shipped profiles stay unchanged:

| Layout | Stock active-script ending | Test repair |
|---|---|---|
| X2D cross-head | `G1 Y256 F18000` | `G1 X0 Y256 F18000` |
| X2D 0.6 nozzle | `G1 Y265 F18000` | `G1 X0 Y265 F18000` |
| H2D | `G1 Y265 F18000` | `G1 X0 Y265 F18000` |
| Snapmaker U1 | Lua `"G90"` step | append `G1 X20 Y220 F1200` after `"G90"` |

Each repair preserves the executed motion while defining both axes. The four
parity tests compare the whole emitted stream, normalizing only the generated-by
line.

## Type1 tower filament length

`WipeTowerWriter::extrude` calls `extrude_explicit` with
`record_length=false` (`src/libslic3r/GCode/WipeTower.cpp:1003-1008`), and
`extrude_arc` passes `false` to `extrude_arc_explicit` (`:1009-1012`). The
underlying routines add to `m_used_filament_length` only when that flag is
set (`:845-855`, `:913-922`). Only `ram()` passes `true` (`:1224-1228`), and
its sole caller is inside the disabled `#if 0` body of
`WipeTower::toolchange_Unload` (`:2585-2641`). `generate_new` clears the
length vector (`:4928-4948`), and every active transfer point accumulates
`get_and_reset_used_filament_length()`
(`:2443-2444`, `:2723-2724`, `:3101-3102`, `:3616-3617`, `:4001-4002`,
`:4111-4112`, `:4228-4229`, `:5302`), which therefore contributes zero.
`get_used_filament()` returns the vector (`WipeTower.hpp:362`), and
`Print.cpp:5486` stores it in the wipe-tower data used by the statistics
footer.

`GCode.cpp:3251-3255` computes each extruder's used length, volume, weight,
and cost from the writer counters plus that zero length vector. The `[g]` and
cost lines are appended only when weight and cost are positive
(`:3271-3277`), and the ordered output emits each line only if an extruder
appended a value (`:3284-3290`); the call site is `:4932-4939`.

Ares port destinations under
`crates/ares-core/src/project_slice/gcode_emit/`:

- `wipe_tower/type1/writer.rs`: `Writer::extrude` passes `(true, true)` to
  `explicit`, recording every linear tower extrusion.
- `wipe_tower/type1/writer/path.rs`: `arc` adds `self.used += amount`
  directly for every fitted arc.
- `wipe_tower/type1/generator.rs` and `wipe_tower/type1/tool_change.rs` add
  `writer.used` to `Generator.used`; `wipe_tower/type1/data.rs:120` exposes it
  through the tower data, and `wipe_tower/integration.rs:51-52` serves it to
  `finish.rs:153-190`.

The footer condition in `finish.rs` already matches `GCode.cpp`. The defect is
the Type1 recording itself: on the gap-100 layout it adds the tower extrusion
length to negative extruder counters, making both weights positive and emitting
two lines upstream omits. On the H2D layout the extruder counters are already
positive, so both implementations emit the lines.

Align the Type1 writer with upstream: pass `(false, true)` from
`Writer::extrude` and remove the direct `self.used` increment in `arc`. Keep
the `used` field and the record parameter, matching the upstream writer shape
and the generator accounting path.

## Included

- Test-side change-script repairs and whole-stream comparisons of the affected
  Type1 tower fixtures.
- Type1 linear and arc extrusion recording parity with the upstream writer.

## Deferred

- Upstream uninitialized-coordinate tower return routes and any geometry,
  spiral-lift, M73, or footer-order change derived from them.
- Type2 tower writers, committed parity fixtures, and shipped profiles.
