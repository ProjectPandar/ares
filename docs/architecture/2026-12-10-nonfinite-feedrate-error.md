# Non-finite feedrate is a typed slicing error

Date: 2026-12-10
Status: implemented for the direct-argv nullable-speed slice in `crates/ares-core/src/slice_error.rs` (`SliceError::NonFiniteFeedrate`), `crates/ares-core/src/project_slice/gcode_emit/motion/format.rs`, and `crates/ares-cli/src/failure/mapping.rs`; parity tests are in `crates/ares-cli/tests/orca_parity/nonfinite_feedrate.rs`.

## Boundary

The Rust destination is the G-code motion writer under
`crates/ares-core/src/project_slice/gcode_emit/motion/`. The narrow conversion
boundary is `motion::format::format_fixed_buf`, reached for feedrate words by
`motion::path::travel_emit::{xy_with_comment, xyz_with_comment}` and
`motion::extrusion::speed`. The existing formatter turns NaN into `F0`
via `scaled.abs() as i64`. The extrusion path has a second substitution:
`motion/path.rs` uses `configured_speed.min(volumetric_speed_limit)`,
which returns the finite limit when the selected role speed is NaN. Unlike
Native's `std::min(speed, limit)` (`GCode.cpp:9647–9649`), Rust's `f64::min`
discards the NaN. Preserve the selected non-finite speed through the motion
calculations so the feedrate conversion rejects it.

The nullable source is intentional: `OrcaFloatOrPercentsNullable::get_at`
(`crates/ares-core/src/options/config_types/vector.rs:87-120`) represents a
`nil` element as `f64::NAN`. The motion option builders consume that value in
`motion/options/build/fields/assemble.rs:61-66` for
`initial_layer_travel_speed` and in `motion/options/build/region.rs:120-126`
for `internal_bridge_speed`. The latter's ordinary default is the
`150%` `internal_bridge_speed` declaration in
`options/region_fields.rs:16`; that default is not a substitute when the
selected nullable element is NaN. The former's ordinary default is the `100%`
`initial_layer_travel_speed` declaration in
`options/process_options/gcode_source.rs:31`; it likewise must not mask a
selected NaN.

## Upstream source and included behavior

Pinned OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` formats every
writer axis through `GCodeFormatter::emit_axis` in
`OrcaSlicer/src/libslic3r/GCodeWriter.cpp:1683-1705`.
At line 1689 it evaluates
`int64_t(std::round(v * pow_10[digits]))`. A NaN feedrate reaches that
conversion and produces the undefined Native F word observed by the premise;
Ares does not port that undefined output.

This slice includes the typed failure at the Ares feedrate conversion and the
CLI report for it. It covers every motion path that reaches the shared
feedrate formatter, rather than maintaining a list of nullable option names.
The two premise keys, `initial_layer_travel_speed` and
`internal_bridge_speed`, are witnesses only; other options that produce a
non-finite feedrate receive the same error. Finite feedrates retain the
existing byte-exact output.

## Error, status, and report

`motion::format::FeedrateFormatter` refuses non-finite values before calling
the fixed formatter. The emission driver turns a recorded failure into
`SliceError::NonFiniteFeedrate` before layer post-processing or output
publication. Unused nullable entries do not reach the formatter and are not
rejected at CLI admission. The error carries the selected plate metadata needed by
the existing slicing report. CLI mapping treats it as an upstream slicing
failure: return code `-100` (POSIX exit status `156`) and the normal
`result.json` family report with `return_code: -100`, the selected plate
index, layer height, wall-loop count, sparse-infill density, and the typed
message `non-finite feedrate cannot be emitted`. No G-code file is written
or compared for the failing witness, and the report is deterministic.

The successful controls use `initial_layer_travel_speed=30,70` and
`internal_bridge_speed=25%`. They compare the complete Native and Ares
G-code bytes except for the generator timestamp/identity line, not only a
marker or the error line. The failing witnesses
assert the Ares status, stderr/report, and absence of a G-code artifact; they
do not compare Ares with Native's undefined bytes.

## Deferred behavior

The upstream NaN-to-integer conversion and its undefined F word remain out of
scope. Other NaN-producing conversions not reached through a motion feedrate
are deferred to their own source-cited slices. This slice does not add a
configuration-key allowlist or a fallback mode.

## All emitted-axis, time-cast, and nullable-vector refusals (TODO 365)

The `nil` value is the nullable sentinel: `Config.hpp:899` maps float nil to
quiet NaN and `Config.hpp:1082-1084` maps int nil to `INT_MAX`; the CLI stores
the sentinel verbatim (`Config.cpp:1873-1918`). Ares ports every comparison
before a cast exactly (`NaN > 0` and `NaN == 0` are false, `std::max/min`
argument order is preserved), and refuses only when the non-finite value or
`INT_MAX` reaches a conversion whose C++ result is undefined or impractical.

- Axis words `F`, `E`, `X/Y/Z`, `I/J`: `GCodeWriter.cpp:1683-1705` casts
  `int64_t(std::round(v * pow_10[digits]))`. A non-finite value at
  `motion::format::Precision` or `FeedrateFormatter` latches the layer and
  returns the existing typed `SliceError::NonFiniteFeedrate` (exit 156,
  `non-finite feedrate cannot be emitted`). The E gate matches
  `GCodeWriter.cpp:1307` (`std::abs(dE) <= epsilon` is false for NaN, so the
  E word is attempted rather than silently skipped). Affected options in the
  365 table: `bridge_speed`, `initial_layer_infill_speed`,
  `initial_layer_speed`, `initial_layer_travel_speed`, `inner_wall_speed`,
  `internal_bridge_speed`, `internal_solid_infill_speed`, `outer_wall_speed`,
  `sparse_infill_speed`, `top_surface_speed`, `travel_speed`,
  `top_solid_infill_flow_ratio` (E), `travel_speed_z` (Z feedrate; Native
  `GCodeWriter.cpp:1179-1183` tests `speed == 0.`, false for NaN, while Ares
  previously tested `> 0.0`).
- Time estimate `M73`: `GCodeProcessor.cpp:1013-1016` `time_in_minutes`
  performs `int((t + 0.5f) / 60.0f)`; non-finite `minutes()` or the progress
  percentage returns the same typed refusal before the cast instead of
  emitting `R-2147483648`.
- `printable_area=nil`: `ConfigOptionPoints::deserialize` (`Config.hpp:1619-1642`)
  yields the finite point `(0,0)` for `nil` (the same value as `0x0`), so
  `to_points` (`PrintConfig.cpp:13783-13786`) casts `0`, not NaN. Ares ports
  the finite value and keeps the raw nil token only for settings export. With
  no bed exclusion, `brim/bed_area.rs` uses the bed polygon directly
  (`Model.cpp:3263` does not call `diff()` without exclude polygons); the STL
  cube with `--printable-area=nil` and `--printable-area=0x0` matches Native
  byte-for-byte (exit 0, object centred on 0,0), `0x0,0x0,0x0,0x0` matches
  Native exit 206, and the 3MF matches Native exit 206 for both nil and 0x0.
- Bed exclusions covering the whole bed: when exclude polygons exist and
  `diff(bed, exclude)` returns an empty vector, Native reads `diff(...)[0]`
  (`Model.cpp:3263`, UB). Ares returns the typed
  `SliceError::BedExcludeCoversBed` with text `bed exclusion leaves no
  printable area` (exit 156, normal plate report) instead of reusing the
  non-finite feedrate error.
- `extruder_max_nozzle_count=nil`: `MultiNozzleUtils.cpp:25-41`
  `build_nozzle_list` loops `group.nozzle_count` (`INT_MAX`) times and Native
  exits 156 with `std::bad_alloc` (`Config.hpp:1082-1084`). The typed
  `PrinterRemainingOptions.extruder_max_nozzle_count` keeps the nullable vector;
  Ares checks its active columns (`nil` in the first `nozzle_diameter` slots;
  `1,nil` keeps Native's single active slot) in `nil_admission::check` and
  returns `SliceError::Slicing { message: "std::bad_alloc" }` with the normal
  plate report, without allocating.
- `gap_infill_speed=nil`: Native gates gap fill on `gap_infill_speed > 0`
  (`PerimeterGenerator.cpp:829,1505`, false for NaN). Ares accepts NaN through
  `validate_non_negative` (`!(value < 0.0)`); without gap fill the G-code
  matches Native exactly, and when a gap-fill move is emitted its F word is
  refused by the axis rule above.
- Undefined `INT64_MIN` formatting is not reproduced; all refusals are
  deterministic typed errors.
