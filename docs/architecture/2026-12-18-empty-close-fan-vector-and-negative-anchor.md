# Empty close-fan vector as registered default, and negative infill anchor

## Boundary and authority

Authority: OrcaSlicer v2.5.0 `40ecc66f7`.

Two value edges where Native has a defined result and Ares currently aborts.

### 1. Empty `close_fan_the_first_x_layers` (UB-derived Native result)

Upstream: `src/libslic3r/PrintConfig.cpp` registers
`close_fan_the_first_x_layers` as `ConfigOptionInts` with default `[1]`.
`src/libslic3r/Config.hpp:670-690` implements `get_at(size_t i)` as

```
assert(!this->values.empty());
return (i < values.size()) ? values[i] : values.front();
```

An empty CLI string operand deserializes to an empty ints vector. In release
builds the assert is compiled out and `values.front()` on an empty vector is
undefined behavior (out-of-range read). Every upstream reader calls `get_at`
without an emptiness guard: `src/libslic3r/GCode.cpp:4375` (machine fan-disable
gate), `src/libslic3r/GCode/CoolingBuffer.cpp:766,773` (cooling ramp), and
`src/libslic3r/GCode.cpp:9586` (belt band layers).

Measured official and seeded Native result for an empty operand is stable and
equals the registered default `1`, on both printers and independent of the
pre-override saved value:

- Stock saves (`close_fan_the_first_x_layers` saved as `1`), x1c and mk4, both
  lanes: the empty-operand G-code body is identical to explicit value `1`; the
  only differences are the generator banner timestamp and the config echo
  (the `; close_fan_the_first_x_layers = ...` line is absent for the empty
  operand and `different_settings_to_system` lists the key). Explicit `0` and
  `2` differ from the empty result in body lines.
- Discriminating measurement: saves edited to
  `close_fan_the_first_x_layers = 2` before the empty override, x1c and mk4,
  both lanes: default (no override) equals explicit `2`; the empty-operand
  body is identical to explicit `1` (only banner and config echo differ) and
  differs from explicit `2` in body lines (fan command placement, e.g.
  `M106 S255`). So the empty-operand read equals the **registered default
  (1)**, not the pre-override profile or saved value.

Rule: port the stable measured result, not the UB mechanism. An empty
`close_fan_the_first_x_layers` vector behaves as the registered default `1`
in every reader; a non-empty vector keeps Native's index-or-first selection.
Do not perform any out-of-range read, do not panic, and do not clamp the
option value.

Ares reader inventory (every use of the option in `crates/ares-core/src`):

- `project_slice/gcode_emit/machine.rs:108-115`: machine fan-disable gate
  (`GCode.cpp:4375`). Currently indexes `close_fan[0]` on empty and panics.
  Empty must mean `1` (`!= 0`): emits `M106 S0` / `M106 P2 S0` when the
  printer has an auxiliary fan, matching the measured Native body on x1c; on
  mk4 the gate is inactive and the measured body still matches.
- `project_slice/gcode_emit/cooling/initialize.rs:44`: builds
  `PartCoolingFanRampConfig.close_fan_first_layers` through `int_at`, which
  currently maps empty to `0`. Consumed by `cooling.rs:198` and
  `cooling/role_fans.rs:69,86` through `ramp(tool).close_fan_first_layers()`.
  Empty must mean `1`; the measured Native body on both printers uses the
  value-1 fan ramp, and leaving empty at `0` would visibly diverge in the
  whole G-code (first-layer `M106` placement).
- `project_slice/gcode_emit/motion/belt_bands.rs:16-24`: `belt_fan_layers`
  (`GCode.cpp:9586`), used on belt printers. It currently maps empty to `0`;
  empty must mean `1` for the same UB port. The x1c and mk4 witnesses do not
  exercise belt printers, but the option default and the same `get_at`
  mechanism apply; keeping it at `0` would leave a reader with a different
  empty result.
- Not readers: `project_slice/gcode_emit/machine/first_filaments.rs:365` and
  `project_slice/gcode_emit/placeholders/flush.rs:63` define generic
  `int_at(values, index)` helpers that map empty to `0`. In the first file
  the helper is called only by `apply_physical_map` for `physical_map`; in the
  second only by `flush_temperature` for a flush temperature fallback. Neither
  touches `close_fan_the_first_x_layers`, so neither changes and neither
  affects the measured body.
- Option plumbing only (not decision readers): `print_source.rs:44` default
  `ints(&[1])`, `print_source.rs:184`, `print_source/wire.rs:54-55`,
  `filament_options/wire/early.rs:60-61`,
  `registry/definitions/metadata.rs:263`,
  `registry/definitions/table/early.rs:88`,
  `profiles/catalog/includes/defaults.rs:22`,
  `profiles/project_refresh/keys/filament.rs:48`, and
  `options/part_cooling_fan.rs` (consumes the ramp value initialized above).

Config echo: an empty ints vector serializes as nil, so the
`; close_fan_the_first_x_layers = ...` line is omitted while the explicit CLI
override is recorded in `different_settings_to_system`. The parity tests
compare the whole G-code except the generator banner, so these header lines
must match Native as well.

Failure model for this edge: panic on empty (`machine.rs`), empty-to-zero
divergence in the cooling ramp or belt layer count, wrong fallback (e.g.
pre-override saved/profile value or another constant), out-of-range read, or
changed non-empty index-or-first selection.

### 2. Negative `infill_anchor` (defined Native behavior)

Upstream: `src/libslic3r/PrintConfig.cpp` registers `infill_anchor` as
`coFloatOrPercent` with no minimum (maximum literal 1000).
`src/libslic3r/Fill/FillBase.cpp:1734-1736` has a debug-only
`assert(params.anchor_length >= 0.)` that is compiled out in release builds.
All downstream uses are well-defined for negative values: the join length at
`:1766` falls back to `anchor_length_max` when `anchor_length <=
SCALED_EPSILON`, and the remaining checks (`:1828`, `:1882`, `:1899`,
`:1973`, `:2049`) are ordered comparisons against `anchor_length` or
`SCALED_EPSILON`.

Measured Native result for `--infill-anchor -1` and `--infill-anchor -1%` on
mk4, official and seeded lanes: exit 0, complete G-code and result.json. The
body differs from the control only in estimated-time lines (`M73`).

Ares boundary: `crates/ares-core/src/fill/connect.rs:49`
`debug_assert!(params.anchor_length >= 0.0)` aborts inside a worker thread.
The existing `join_length` helper (`connect.rs:13-19`) and the `anchor_length >
scaled_epsilon` guards in `connect/apply.rs` already match the upstream
branch. Remove only the debug assertion; do not replace it with a clamp or
floor and do not change the non-negative path.

Failure model for this edge: assertion kept (or replaced by an error/clamp),
different join behavior for negative values, or changed non-negative anchor
output.

## Fixture and public CLI coverage

Fixtures are the repository stock projects
`tests/parity/adaptive-cubic-bodies/x1c-stock.3mf` (x1c) and
`tests/parity/adaptive-cubic-bodies/mk4-stock.3mf` (mk4). Each parity case
resaves the stock project with Native `--export-3mf saved.3mf <stock>` (the
same provenance as the census saves) and runs both engines with the identical
argv `--slice 1 --outputdir out <option argv> saved.3mf`.

Cases (live Native comparison, no hardcoded Native output):

- x1c `--close-fan-the-first-x-layers ''`: exit 0, same stdout/stderr,
  inventory, log and result.json (elapsed normalized), and whole G-code
  normalized only by the generator banner.
- x1c `--close-fan-the-first-x-layers 2` control: non-empty path unchanged.
- mk4 `--infill-anchor -1` and `--infill-anchor -1%`: same comparison.
- mk4 `--infill-anchor 20` control: non-negative path unchanged.

The tests live in a nested module under the existing
`crates/ares-cli/tests/orca_parity/cli_slice_plates.rs` child module (the
root `orca_parity.rs` stays frozen), reusing the existing resave and
whole-output comparison helpers and the lane-aware Native runner.
