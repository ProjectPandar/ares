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
