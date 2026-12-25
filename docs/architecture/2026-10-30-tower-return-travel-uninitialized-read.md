# ARD: Type1 tower return travel reads uninitialized upstream state

Date: 2026-10-30
Status: accepted
Scope: `change_filament_gcode` scripts that omit either X or Y motion
words, when Type1 tower return travel uses `is_used_travel_avoid_perimeter`.

## Decision

Ares does not reproduce the upstream uninitialized-memory read that
drives Type1 tower return travel when a script leaves either axis unset.
Fixtures in that class are an upstream-UB no-witness boundary. Ares
keeps its defined behavior: the parsed start is zero-initialized and,
when the segment to the ray hit does not cross the avoid box, no entry
is found and the travel is the direct two-move route.

## Upstream boundary

At OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/GCode.cpp:1521-1524` declares `Vec3f gcode_last_pos;`
  without initialization and reads its X/Y components after parsing.
  `WipeTowerIntegration::append_tcr` passes the converted position to
  the router at `:1538`. The non-avoid branch (`:1515-1518`) goes
  directly to the wipe start without parsing an axis position.
  `prime_tower_skip_points` enables avoidance at `:1226-1227`, except
  during a nozzle change that stays on the same extruder.
- `src/libslic3r/GCode/GCodeProcessor.cpp:4331-4393`
  (`get_last_position_from_gcode`) writes X/Y only when it parses the
  corresponding ` X` / ` Y` words in motion commands; absent axes
  retain uninitialized memory.
- `GCode.cpp:968-997` computes the intermediate waypoints of
  `generate_path_to_wipe_tower` by intersecting the segment from that
  parsed start to the ray hit with the avoid box.

## Observed Native behaviour

Earlier repeated runs across both oracle binaries observed a stable
leftover value: the Y component alternated between exactly minus
132.0 mm and minus 120.0 mm by toolchange parity, and the X component
converts to the most negative scaled integer, consistent with a
NaN/garbage float cast. The resulting routes are byte-identical
between the two Native builds; the only inter-build difference is a
one-second estimate variance that shifts remaining-time lines.
Reproducing these routes byte-exactly would require encoding that
stack garbage into Ares, which this decision forbids.

That earlier stability is not a determinism guarantee. Later official
2.5.0 self-replays of the BBL no-selection fixture selected different
return routes and M73 positions, including under single-CPU affinity.
A retained Prusa macro replay pair also differed at the tower-return
route. These observations and the source read identify the UB boundary;
they do not measure the official binary's uninitialized operands or
establish a load/thread cause. M73 remains part of the comparison.

Stock H2C dual-material projects reach this branch with
`prime_tower_skip_points=1`. The 0.2, 0.6, and 0.8 mm same-diameter presets
and the 0.6 mm Standard/High Flow pairing use the H2C change template.
In the 0.6 mm Manual project, the active second-layer script provides
Y but no X. Its last parsed Y is 265 mm.
Both Native executables emitted an intermediate waypoint at X 202.3,
Y 234.904 mm; Ares emitted X 202.3, Y 238.485 mm from its defined start
at X 0, Y 265 mm. The actual wipe entry at X 224.587, Y 234.904 mm was
identical. The Native waypoint does not establish a value for the
uninitialized X.

A Type1 variant of `tests/parity/by-object-filament-header/mixed-parts-by-object-tower.3mf`
with `prime_tower_skip_points=1` reaches the same read. The project
configures three filament slots on one physical nozzle and selects
only T0 and T1. The `M600` change script supplies neither X nor Y.
At the first divergent return, a local Native probe observed the
minimum signed 64-bit integer for X and zero for Y after conversion to
scaled coordinates. Ares started at zero on both axes. The avoid box,
2 mm clearance, bed polygon, and all four strict corner-containment
results agreed. The observed Native start is an artifact of the
uninitialized read covered by this decision.

Appending only `G1 X110 Y110 F9000` to the change script defines both
axes while keeping skip points enabled. Official and seeded Native
both match all 15,955 lines of the Ares stream after generator-line
normalization.

An unsliced H2C 0.6 Standard `1;6` GUI save also reaches this boundary
with two PLA slots, a used 50/50 mixed slot, Auto For Flush by layer,
and **Mixed color sublayer** enabled under Process → Global → Quality →
Layer height. The stock tower and `prime_tower_skip_points=1` stay on.
Both Native `--slice 0` runs emit a cross-head toolchange. The expanded
PLA template supplies parseable X but moves Y only with `G387`; the
position parser accepts G0/G1/G2/G3, not `G387`. `append_tcr` retains
avoidance for this cross-head switch (`GCode.cpp:1226–1227`) and reads the
unset Y at `:1521–1538`. The stock replay is diagnostic only: there is no
parity fixture for it and its travel and downstream timing do not supply
expected values. The fixed-sublayer comparison uses a tower-off derivative.

A tower-host script taking the avoid branch must provide parseable
values for both X and Y. Disabling `prime_tower_skip_points` takes the
non-avoid branch and leaves the stock script intact; a towerless host
avoids the Type1 return path entirely.

## Consequences

- No travel-fix slice; `wipe_tower/type1/travel.rs` stays as the
  semantically defined port.
- Parity fixtures for toolchange scripts must initialize both X and Y in
  the change script, use a genuinely towerless host, or disable the
  perimeter-avoiding tower return when that route is not under test.
- `tests/parity/summary/wipe-tower.3mf` keeps the tower enabled to
  exercise Model Filament accounting in the estimation footer. Its
  generator sets `prime_tower_skip_points` to `"0"`, selecting direct
  return travel (`GCode.cpp:1226,1513-1524`) because the executed
  nozzle-change script moves Y and Z but leaves X unchanged.

## Towerless fixture repair

`Config.cpp:985,1008,1060-1063` (`load_from_json`) accepts string and
array values but rejects a numeric scalar. Both
`tests/parity/m1020-filament-change/towerless-change.3mf` and
`tests/parity/template-macro/prusa-xl-change-filament.3mf` encoded
`enable_prime_tower` as numeric `0`; retained Native output exported
`enable_prime_tower = 1`. Their no-XY scripts therefore reached this UB
boundary despite the intended towerless premise.

Change only that field's wire type to string `"0"` in each fixture.
Keep both scripts byte-identical and synchronize all three frozen-hash
consumers. The Prusa fixture is an X1 Carbon host carrying the verbatim
XL script, not a complete XL machine profile; it retains the no-XY,
towerless contract in `placeholder-macro-block-statements.md:77-85`.
The BBL selection and Ender3 sibling fixtures already use string `"0"`
and remain unchanged. M1020/nozzle, tool-selection, macro-block,
API/CLI and whole-stream assertions and comparators remain unchanged.

Validation requires six consecutive consistent official Native outputs
per new input under the existing generator-line normalizer, effective
`enable_prime_tower = 0` with no tower segments, and all five related
cases in official and seeded modes. Seeded output cannot establish
official Native stability. This is a test-input repair, not a travel
implementation change or an emulation of upstream UB.

## Addendum: Planar Cut cap lookup

- `src/libslic3r/TriangleMeshSlicer.cpp:2399-2405` dereferences `end()` on a nonempty vertex map when `lower_bound` returns `end()` and the forward scan finds nothing. Ares starts its backward scan at the preceding valid entry, if one is eligible.

## Addendum: Manual Hybrid machine envelope

At `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, `PrintConfig.cpp:11687–11689` makes no machine-variant columns for a Hybrid head with no reported volume keys. The legacy H2C Manual archive has one remaining normal/silent pair, but both heads print. `GCode.cpp:5448–5458` indexes `v.values[extruder * stride]` unconditionally: head index 1 with stride 2 reads outside the two-element vector. Orca completed the `--slice 0` probe in both lanes and reported E speed 30, E acceleration 30000, travel acceleration 20000, and E jerk 2.5. Those observations do not define upstream behavior or serve as parity expectations.

Ares takes the maximum only across existing normal columns for used heads. If none exist for an emitted limit, it returns an input error instead of inventing a column.

The same archive has two nozzle diameters but only one nozzle volume. `GCodeProcessor.cpp:3147–3150` asserts equal lengths and sizes the volume vector to one; with assertions disabled, the tool-change reset at `:8099` indexes that vector at head 1. Ares uses zero retained purge volume for an absent column, the same default it uses for a missing nozzle volume in Elegoo purge accounting. It leaves present values, including nils, unchanged.

The legacy no-count Hybrid archive tests only defined Ares behavior. Native Hybrid parity uses populated-inventory witnesses with the required columns present.

## Addendum: Support next extruder past the filament count

At `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, a support layer with no object extrusion, `support_filament = 0` and a set `support_interface_filament` picks its base filament in `GCode/ToolOrdering.cpp:962-989`. `get_next_extruder` walks `Print::extruders()`. That list includes a raw height-range, volume or object `extruder` above the filament count (`Print.cpp:705-726`). It then reads `wipe_volumes[extruder_interface - 1][extruder_id]` with `operator[]` (`:978-983`). For an id at or past the matrix width, that read is out of range. Upstream behaviour there is undefined, and no Native value is ported.

Ares (`project_slice/gcode_emit/tool_ordering/collect.rs`, `next_support_extruder`) skips a candidate at or past the flush matrix width: a filament that does not exist has no flush entry. It picks among the existing columns only. Ares makes no parity claim on that path, and fixtures keep support off when a raw id exceeds the count. See [raw extruder above the filament count](raw-extruder-above-filament-count.md).

## Stock templates and explicit-X witness (2026-12-23)

The uninitialized axes are independent: a template that moves only in Y leaves
`pos.x()` unset, a template that moves only in X leaves `pos.y()` unset, and a
template with no executed XY move leaves both unset. In `GCode.cpp:1521-1523`,
`Vec3f gcode_last_pos;` is declared without initialization and the return of
`GCodeProcessor::get_last_position_from_gcode` (`GCodeProcessor.cpp:4331-4418`)
is ignored; the parser writes only axes that appear in executed
`G0`/`G1`/`G2`/`G3` words. `toolchange_gcode_str` at `:1522` is the rendered
`change_filament_gcode` plus the toolchange command; `nozzle_change_gcode_trans`
is prepended to `end_filament_gcode_str` at `:1257`, not to this string, so the
stock empty nozzle-change setting does not define an axis here. A template's
`{else}` branch for `next_filament_id == 255` emits
`G1 X[x_after_toolchange] Y[y_after_toolchange]`, defining both axes; custom
scripts can also define an axis.

`wipe_avoid_perimeter` in the template is the same bool as
`is_used_travel_avoid_perimeter` (`GCode.cpp:1226-1227,1449`). When it is false,
`:1515-1518` travels straight to the tower start and `gcode_last_pos` is never
declared or read, so a skipped-points path does not enter this UB. All shipped
Bambu Lab process profiles inherit the `PrintConfig.cpp:8449-8452` default
`prime_tower_skip_points=true` (no shipped BBL process or machine profile
overrides it).

Stock templates reaching the read on the normal `next_filament_id < 255`
branch, with the stock default skip points on:

- `Bambu Lab H2C 0.4 nozzle`, 2.5.0 stock template: `G1 X{wipe_avoid_pos_x}`
  defines X; Y is moved only by `G387`, which the parser ignores, so **Y is
  unset** (unless the TPU High Flow branch executes `G1 X30 Y30`/`G1 X300 Y30`).
  The saved H2C 0.6 script from profile 02.08.01.55
  (`h2c-0.6-two-heads.3mf`) is the older shape: it sets Y (last `G1 Y265`) and
  leaves **X unset**.
- `Bambu Lab A2L 0.4 nozzle`, 2.5.0 stock template: no executed XY motion
  words in this branch, so **both X and Y are unset**.
- `Bambu Lab X2D 0.4 nozzle`, 2.5.0 stock template: `G1 Y256` defines Y;
  **X is unset**.
- `Bambu Lab P2S 0.4 nozzle`, 2.5.0 stock template: `G1 Y247`, `G1 Y217`,
  `G1 Y256` define Y; **X is unset**.

The `next_filament_id == 255` else branch defines both axes on all four.
`Bambu Lab H2D`, `H2D Pro`, and `H2S` 2.5.0 stock templates define both axes
whenever the read happens (`G1 Y320`, `G1 X{wipe_avoid_pos_x}`, `G1 Y295`,
`G1 Y265`), and skip points off skips the read, so they are unaffected.
`Bambu Lab X1`, `X1 Carbon`, `X1E`, `P1P`, `P1S`, `A1`, `A1 mini` and the
shipped Qidi `type1` templates execute both an X and a Y motion word; neither
axis is unset. The Type2 `append_tcr2` path initializes `last_gcode_pos` from
the writer position (`GCode.cpp:1790`) and is not affected.

With the last executed move changed to `G1 X100 Y265 F18000` or
`G1 X300 Y265 F18000` (saved H2C, tower on both sides) and
`G1 X50 Y256 F18000` or `G1 X230 Y256 F18000` (saved X2D slice 2), both axes
are defined: official and seeded Native each repeated identically over five
runs and matched Ares complete output except the `; generated by` line. The
`Y230.557` vs `Y230.556`, the `Y234.904`/`Y238.485` route choice, and M73
ordering were therefore consequences of the unset start. Ares keeps its
deterministic zero start when an axis is unset and makes no byte-equality claim
against Native's undefined value.

## Addendum: cooling time of `G4 P` without `S`

Authority: OrcaSlicer v2.5.0 `40ecc66f7`, `CoolingBuffer.cpp:562-569`. The
cooling buffer searches a `G4` line for `S` and `P` and tests both positions with
`pos > 0`, which is also true for `std::string::npos`. Without an `S` it calls
`atof` on `sline.c_str() + npos + 1`, an address outside the string.

Measured on a two-filament cube with the dwell in `change_filament_gcode`:

| Line | Dwell in the layer time, official and seeded Native | Ares |
| --- | --- | --- |
| `G4 S3` | 3 s | 3 s |
| `G4 P3000 S0` | 0 s | 0 s |
| `G4 P3000` | 0 s | 3 s |

The address wraps around to the start of the line in both lanes, where `atof`
finds no number. Ares keeps the milliseconds the branch was written to read and
makes no byte-equality claim for slowed layers with such a line. The time
estimate is not affected: `GCodeProcessor::process_G4` reads `P` correctly.
