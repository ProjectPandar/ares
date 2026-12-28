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

- Port the binary64 cosine into `scalar_math::sin_f64` (`cos_f64`) from the
  same CORE-MATH revision's sincos tables and argument reduction: the
  fast path adds the `pi/2` half-quadrant offset to the reduced index and
  combines the double-double sine/cosine table pair with the residual
  polynomial; the accurate path reuses the 128-bit Payne-Hanek reduction
  with the same offset. `sin_f64(FRAC_PI_2 - x)` is no longer used because it
  rounds `x` before reduction (99,543 / 200,000 random angles and 90 degrees
  differed in the last bit).
- Use `scalar_math::sin_f64`/`cos_f64` in `fill/cross_hatch/transform.rs`
  and `fill/checked_rotate.rs::rotate_points`, so rotated contours use the
  same trig as the hatch lines.
- Use `scalar_math::atan2_f64` in `motion/arc.rs::polar_scaled` and the four
  angle checks in `motion/arc/retained.rs`; this makes both arc direction
  selection and its length/time accumulation identical across targets.

## Included and deferred

### Proof against glibc

On the Linux tank build, comparing the ported functions to glibc 2.44 over
10,000,000 random arguments in `[-100, 100]` (pairs for `atan2`) and all 1,441
multiples of 15 degrees from -10,800 to 10,800 degrees:

| function | 15-degree multiples | 10M random | max difference |
|---|---:|---:|---:|
| `sin_f64` | 2 | 13,777 | 1 ULP |
| `cos_f64` | 2 | 13,734 | 1 ULP |
| `atan2_f64` | 2 | 8,680 | 1 ULP |

The differences are all one last-bit step and are glibc's own rounding error:
a 120-digit decimal check of `sin(-75.13642429835589)` gives bits
`3fd0907dc1930661` (the ported CORE-MATH result) while glibc returns
`...0662`. For native Ares this means the ported functions are correctly
rounded (CORE-MATH) and can differ from glibc-built OrcaSlicer by 1 ULP on
those rare arguments; the browser and native Ares builds are byte-identical
to each other because they call the same ported code.

### Higher-precision proof

The ported `cos_f64` small accurate path includes the `x^4/24` term in the
low part of `1 - x^2/2` (`scalar_math/sin_f64/accurate.rs`). Against an MPFR
256-bit reference rounded to binary64 (not glibc) at 500,000 arguments in
`[2^-26, 2^-16]` and 2,000,000 random arguments in `[-100, 100]` (pairs for
`atan2`), `sin_f64`, `cos_f64` and `atan2_f64` all have 0 differing results
(`~/ares-evidence/w38/todo624/probe-math/mpfr-proof.txt`, `mpfr_probe.rs`).

Included: the crosshatch and arc/timing differences from TODO 614 (the 26
native-vs-browser jobs). Deferred: other platform trig call sites that do not
affect the audited differences (wipe-tower/cone/geometry helpers, spiral lift,
scarf and 3MF/STL rotation math); they can adopt the same scalar helpers when
their own witnesses are isolated. `sqrt`, `round`, `floor` and `ceil` were
probed identical for the sampled values and stay platform intrinsics.
