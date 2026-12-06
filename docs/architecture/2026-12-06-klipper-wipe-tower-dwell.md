# Klipper wipe-tower dwell command

## Upstream boundary

This is a Rust rewrite slice of OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), specifically `src/libslic3r/GCode/WipeTower.cpp:724–729`, `wait_command(GCodeFlavor, float)`, and the two writer wait methods in `WipeTower.cpp:1255–1261` and `WipeTower2.cpp:662–668`.

`wait_command` has two complete flavor branches:

- Klipper returns `G4 P` followed by `std::lround(seconds * 1000.f)` and a newline. The `1000.f` operand makes the duration conversion a floating-point-32 multiply before the round. `std::lround` supplies the upstream integer rounding behavior.
- Every other flavor returns `G4 S` followed by `Slic3r::float_to_string_decimal_point(seconds, 3)` and a newline.

Both upstream writer methods omit the command when the duration is exactly `0.f` before delegating to `wait_command`.

## Rust destination

`crates/ares-core/src/project_slice/gcode_emit/wipe_tower/writer/commands.rs::Writer::wait` is the destination for the complete `wait_command` behavior. The Type2 `Writer` already stores `GCodeFlavor`; `Generator::writer` receives `settings.printer.gcode.gcode_flavor` in `generator.rs` and passes it to `Writer::new`. The change belongs in this single writer method rather than in a postprocessor or a caller-specific branch.

For non-Klipper output, Rust `{seconds:.3}` already has the required fixed-three-decimal spelling, including trailing zeros. A formatter comparison using the witness values `1.2`, `0.1255f32`, and `1.2345f32` produces `1.200`, `0.125`, and `1.235` in both implementations. No separate formatter or trimming rule is needed. The `0.1255f32` value also demonstrates why the source type and operation order matter: its millisecond product is approximately `125.499992`, which rounds to `125`; `1.2345f32` produces `1234.5`, which rounds to `1235`.

## Ares wait call-site mapping

The active Ares wait callers are both in the Type2 unload path:

| Rust site | Upstream site | Meaning | G-code flavor at the call |
|---|---|---|---|
| `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/unload.rs:74` | `WipeTower2.cpp:1542` | The active MK4 MMU3 `1.5`-second wait after disabling filament monitoring. | Yes. The `Writer` stores the generator's `GCodeFlavor`. |
| `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/unload.rs:181` | `WipeTower2.cpp:1685` | The SEMM cooling-park wait using `filament.delay`. | Yes. The same flavor-bearing `Writer` is used. |

Ares Type1 has no active caller of `Writer::wait`: its `type1::writer::Writer` does not expose a wait method, and the corresponding upstream Type1 caller at `WipeTower.cpp:2703` is inside the disabled `#if 0` body. Type1's existing settings-flavor use for planner flushing is unrelated to dwell emission. No Type1 wait path is added by this slice.

## Included behavior

- Select `G4 P<milliseconds>` only for `GCodeFlavor::Klipper`.
- Compute the Klipper milliseconds with the source-equivalent f32 multiply before `lround`.
- Select `G4 S<seconds>` for every non-Klipper flavor with fixed three-decimal formatting matching `float_to_string_decimal_point(seconds, 3)`.
- Preserve the exact-zero omission before command emission.
- Preserve both Type2 caller durations, their order relative to surrounding commands, and existing planner-queue flushing.
- Verify the public project-slicing output against OrcaSlicer for delayed and zero-delay Type2 towers in Klipper and a non-Klipper control. Delayed Klipper output must use `G4 P125` for the `0.1255` witness and `G4 P1235` for the `1.2345` witness; the non-Klipper control must retain `G4 S0.125` and `G4 S1.235`. Whole-file comparison remains required after only the established banner normalization, including `M73` and estimates.

The existing processor already interprets `P` as milliseconds and `S` as seconds in `gcode_emit/processor/delays.rs`; no processor or duration-unit change is included.

## Deferred behavior and boundary

The disabled Type1 unload body, any new Type1 dwell implementation, planner-flush behavior, temperature synchronization, motion, retraction, and unrelated wait commands remain deferred. No global G-code replacement or fixture-specific production branch is permitted.

The separate Type1 X2D travel lead remains outside this slice. Its stock terminal command has a missing X and therefore stays at the existing uninitialized-position boundary. This slice does not supply an X, change travel generation, or claim parity for that undefined-behavior case.

The existing Type2 planning, cooling moves, filament-delay sourcing, and output assembly remain temporary compatibility shells around the cited `WipeTower2` boundary; this document specifies only the missing writer command semantics.
