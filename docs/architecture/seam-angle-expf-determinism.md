# Deterministic seam-angle binary32 exponentiation

## Source boundary

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) evaluates
binary32 exponentials in `src/libslic3r/GCode/SeamPlacer.cpp`:

- `:75–79` `gauss(value, mean_x_coord, mean_value, falloff_speed)` computes
  `std::exp(exponent)` and `std::exp(1.0f)` for the gaussian penalty;
- `:82–89` `compute_angle_penalty(ccw_angle)` combines `gauss(ccw_angle, 0,
  1, 3)` with `1.0f / (2 + std::exp(-ccw_angle))`;
- `:2007–2009` builds the aligned seam-string weight
  `1.0f / (0.1f + compute_angle_penalty(angle))`.

In `crates/ares-core/src/project_slice/seam_placement.rs`, `gauss_penalty`
(`:36–42`) and `angle_penalty` (`:373–380`) currently approximate these calls
with `f64::from(x).exp() as f32` and `1.0_f64.exp() as f32`. That was the
earlier ARD-0082 workaround for native/WASM `expf` disagreement, but it is not
the upstream binary32 operation: on a real seam weight it produces
`3feb2543` where glibc `expf` produces `3feb2544` for angle bits `bf5aa2ca`.
The one-ULP weight difference changes the aligned seam-string fit and the
seeded x1c wipe endpoint. `gauss_penalty` and `angle_penalty` share this owner,
so both functions and both `exp(1.0f)` normalisations must use the same
deterministic binary32 routine.

## Observed numerical contract

The seeded x1c saved project (`saves/seeded/x1c/saved.3mf`, SHA-256
`7195cfe5024909f9f46b338d69bbf7633ee1cad6cb6236b78ca530f076135561`) sliced
with `--slice 1 --outputdir out --fuzzy-skin external --wall-generator arachne`
differs from Native at row 01095 after generator-banner normalization:

- Native line 16535: `G1 X127.67 Y149.244 E-.09641`
- Base Ares line 16535: `G1 X127.67 Y149.243 E-.09641`

The causal weight is layer-1 candidate index 176, angle bits `bf5aa2ca`:
glibc `expf` yields `3feb2544`; the f64-rounding approximation yields
`3feb2543`. Replaying the same observations and fitted string changes Ares's
weighted fit and final seam integer target from `(-2128023, 23414443)` to
`(-2128020, 23414442)`, matching the Native seam and wipe endpoint
`(-2162128, 23435335)`.

## Reference implementation and provenance

The Native oracle is the dynamically bound x86-64 glibc 2.44 `expf` from
`libm.so.6`, resolved through `sysdeps/x86_64/fpu/multiarch/e_expf.c`.
`e_expf-fma.c` compiles the generic `sysdeps/ieee754/flt-32/e_expf.c` body
with `__expf_fma` and `-mfma`; `ifunc-fma.h` selects it when FMA and AVX2 are
available. On the host, `expf` resolves to `__expf_fma` and the fused
operations are: `InvLn2N * xd + SHIFT`, `InvLn2N * xd - kd`,
`C[0] * r + C[1]`, `C[2] * r + 1`, and `z * r2 + y`.

Translate the algorithm and N=32 data table from
[Arm optimized-routines, revision
`20859d3fd9e797dde592c489c8ef7d383f778620`](https://github.com/ARM-software/optimized-routines/tree/20859d3fd9e797dde592c489c8ef7d383f778620/math):
`math/expf.c` and `math/exp2f_data.c`. These files declare
`MIT OR Apache-2.0 WITH LLVM-exception`; use the MIT option and retain Arm's
attribution and license notice with the translated source. Use the glibc 2.44
source and resolved machine code only to establish reference behavior and
fusion points, not as source to copy. Do not copy the LGPL implementation.

The table and constants needed by `expf` are `tab[32]`, `shift`
(`0x1.8p+52`), `invln2_scaled` (`0x1.71547652b82fep+5`), and `poly_scaled`
(`0x1.c6af84b912394p-20`, `0x1.ebfce50fac4f3p-13`, and
`0x1.62e42ff0c52d6p-6`). `shift_scaled` and unscaled `poly` are not used by
`expf` and are omitted from the port.

## Rust destination

Add `crates/ares-core/src/scalar_math/expf.rs` with a private pure-Rust
`pub(crate) fn exp(x: f32) -> f32`, and declare it in `scalar_math.rs`. Use the
same binary64 intermediates, table indexing, double-to-float narrowing, and
special cases as the reference:

- `-inf` returns `+0.0`; nonfinite inputs otherwise return `x + x`;
- `x > 0x1.62e42ep6f` returns `+inf`; `x < -0x1.9fe368p6f` returns `+0.0`;
- `x < -0x1.9d1d9ep6f` returns the may-underflow value `0x1p-149`
  (`0x00000001`);
- `top12(x) & 0x7ff >= top12(88.0f)` enters those exceptional checks.

Use `f64::mul_add` exactly at the five fused operations above, and keep the
remaining multiplications, additions and narrowing separate. `mul_add` is one
rounding on native and WASM, so no target dispatch or platform `f32::exp`
remains. `errno`, floating-point exceptions, rounding-mode changes, and NaN
payload policy are outside this contract.

Replace all five `exp` evaluations in `seam_placement.rs::gauss_penalty` and
`angle_penalty` (including both `1.0_f32.exp()` normalisations) with
`crate::scalar_math::expf::exp`. Keep the surrounding f32 arithmetic, seam
candidate ranking, spline fitting, loop projection, fuzzy-skin casts, wipe
clip, and G-code formatting unchanged.

## Acceptance criteria

1. **Exhaustive native scalar comparison.** Use a reproducible program outside
   the repository, not a committed test, compiled with the exact candidate
   source. Enumerate all 2^32 binary32 bit patterns (or at minimum every f32 in
   `(0, 1]` and `[-pi, pi]`) against the dynamically bound host glibc 2.44
   `__expf_fma`, comparing `to_bits` exactly and preventing constant folding.
   Record the candidate source hash, build command, glibc version/resolved
   variant, input count, and mismatch count. Required: zero mismatches. Also
   compare the replaced `f64::from(x).exp() as f32` approximation over the same
   domain and report its mismatch count to show the fixed error.
2. **Seeded public parity row.** Add a live-Native parity row for the seeded
   x1c project above with `--fuzzy-skin external --wall-generator arachne`,
   failing first on base and passing with complete ordered-byte equality after
   generator-banner normalization. Keep the existing seam and wipe controls in
   both lanes.
3. **WASM leg.** Run the existing WASM wipe parity route from ARD-0082 (or the
   nearest existing WASM seam route) and report the result. No platform `expf`
   fallback is allowed on any target.
