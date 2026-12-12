# Outer-wall volumetric speed on the non-tower toolchange path

Upstream computes `outer_wall_volumetric_speed` in one helper
(`GCode.cpp:760-774`): the cap is
`filament_max_volumetric_speed.get_at(filament_variant_idx)`, the
diameter is `filament_diameter.get_at(filament_id)`, the line width is
the default region's `outer_wall_line_width` resolved against that
diameter with fallback to the default object's `line_width` and then
the diameter itself, the flow is built at
`nozzle_diameter.get_at(extruder_id)`, and the result is
`outer_wall_speed.get_at(extruder_id) * flow.mm3_per_mm` capped at the
filament maximum. Three call sites feed it the same way:

- persistent placeholder: `GCode.cpp:4059-4062`, keyed on the initial
  non-support filament;
- Type1 tower dynamic config: `GCode.cpp:1322-1323` in
  `WipeTowerIntegration::append_tcr`, keyed on the toolchange's new
  filament (`new_fi` from `GCode.cpp:1319`);
- non-tower toolchange: `GCode.cpp:11212` in `GCode::set_extruder`
  (`new_fi` from `GCode.cpp:11122`), inserted into the dynamic config
  at `GCode.cpp:11219` and consumed rendering `change_filament_gcode`
  at `GCode.cpp:11355`.

Ares already ports the first two sites. The persistent insert
(`placeholders.rs` `insert_outer_wall_volumetric_speed`) selects the
non-support filament, its variant column via
`resolved.filament_config_index`, and its mapped extruder. The tower
insert (`wipe_tower/type1/dynamic.rs`) computes the same value for the
new tool. The non-tower path does not insert the key at all:
`tool_transition/change.rs` builds the render config from
`placeholders::base_config` (which carries the persistent
non-support value) and `tool_transition/change/dynamic/mod.rs`
`insert` adds the other `set_extruder` dynamic fields but never
`outer_wall_volumetric_speed`, so a `change_filament_gcode` template
that references the placeholder renders the initial non-support
filament's value for every non-tower toolchange. On the witness below
(that value is 6.0, capped from an uncapped 15.0833) the initial
toolchange to filament 0 renders `F2.5` where Native renders
`F6.28466` (0.42 line width, 0.2 layer height, 0.4 nozzle, speed 200;
filament 0's variant cap is 21 against filament 1's 6).

Fix: extract the helper computation into one Ares function,
`outer_wall_volumetric_speed(traversal, (filament, variant, extruder))`
in `placeholders.rs`, implementing `GCode.cpp:760-774` once — diameter
by filament id, region/object/diameter width fallback with percent
widths resolved against the filament diameter, flow at the extruder's
nozzle diameter, speed by extruder column, cap by variant column with
the existing first-column fallback. The persistent insert calls it
with the initial non-support filament (its current selection plus the
variant/extruder accessors it already uses); `change/dynamic`'s
`insert` calls it with the new filament, its
`resolved.filament_config_index`, and its mapped extruder, and inserts
the result so it overrides the persistent value for that render. The
tower dynamic insert keeps its own computation in this slice
(measured matching Native on the witness); unifying its width/cap
selection behind the same helper is deferred. Included behaviour is
exactly the helper extraction, the persistent insert's routing through
it (unchanged on the witness fixtures), and the new non-tower insert.
Deferred: percent-width cases no witness exhibits, and any
tool-vs-variant cap separation in the tower dynamic insert.

Witness: `tests/parity/bbl-type1-tower/support-caps-toolchange.3mf`,
the tracked flipped-support project (`filament_is_support=["1","0"]`,
expanded variant caps `[21,29,6,22]`) with the stock A1
`change_filament_gcode` volumetric line prepended (a user-editable
machine setting; the placeholder reference is stock on A1/A1 mini),
resaved through official Native (`--export-3mf`) and frozen by sha256
`c01e612c0d7c7bd6f576f3b52cd99ec3f2537b00767af5aec8ad65e6ef3af5eb`
(Native resave byte order is not deterministic, so the fixture is
frozen by hash like every tracked fixture). Whole-G-code comparison
in both Native lanes: before the fix the only body difference is the
initial toolchange line (`F2.5` against Native `F6.28466`); after the
fix the outputs match. The tracked flipped fixture (whose
`change_filament_gcode` does not reference the placeholder) and the
Type2 tower parity subset pass throughout.
