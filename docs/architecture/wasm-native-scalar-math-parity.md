# Wasm/native scalar math parity on the slicing path

Status: Accepted slice specification.

## Decision and upstream boundary

The browser build (wasm32) and the native build link different scalar math
libraries: wasm32-unknown-unknown uses compiler-builtins' portable `sin`,
`cos`, `atan2` implementations, while the native Linux build uses glibc.
A native/wasm probe of the same exported functions showed last-bit
differences (binary64 bit patterns) on random arguments:

- `sin`: 79 / 2,360 arguments differ (e.g. `-0.8079306852453279` native
  `8b8133daa821e7bf`, wasm `8c8133daa821e7bf`).
- `cos`: 70 / 2,360 arguments differ (e.g. `-0.8370639980055117` native
  `8b87a0e8bd6de53f`, wasm `8a87a0e8bd6de53f`).
- `atan2`: 365 / 2,002 argument pairs differ (e.g. `(-892.4135156398496,
  -63.42081370032)` native `8c4cef0e9844fabf`, wasm
  `8d4cef0e9844fabf`).
- `sqrt` and `round`: 0 / 2,360 differences on the sampled values.

The slice path still called the platform functions in three places that the
TODO 614 audit exposed: crosshatch path rotation
(`fill/cross_hatch/transform.rs:23-24`), arc polar-angle/retained-arc checks
(`project_slice/gcode_emit/motion/arc.rs:240`,
`motion/arc/retained.rs:107-125`), and arc-length/time accumulation derived
from those angles. `crates/ares-core/src/scalar_math` already owns ported
CORE-MATH routines (`sin_f64`, `atan2_f64`, `sincosf`, `acosf`, `expf`).

## Ares destination

- Add `scalar_math::cos_f64(x) = sin_f64(FRAC_PI_2 - x)` beside the ported
  binary64 sine.
- Use `scalar_math::sin_f64`/`cos_f64` in `fill/cross_hatch/transform.rs`.
- Use `scalar_math::atan2_f64` in `motion/arc.rs::polar_scaled` and the four
  angle checks in `motion/arc/retained.rs`; this makes both arc direction
  selection and its length/time accumulation identical across targets.

## Included and deferred

Included: the crosshatch and arc/timing differences from TODO 614 (the 26
native-vs-browser jobs). Deferred: other platform trig call sites that do not
affect the audited differences (wipe-tower/cone/geometry helpers, spiral lift,
scarf and 3MF/STL rotation math); they can adopt the same scalar helpers when
their own witnesses are isolated. `sqrt`, `round`, `floor` and `ceil` were
probed identical for the sampled values and stay platform intrinsics.
