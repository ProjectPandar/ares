# Loaded mixed-ratio conversion range

Extend [loaded mixed-ratio tokens](loaded-mixed-ratio-tokens.md) in `crates/ares-core/src/options/validation/loaded/mixed_components.rs`. The pinned OrcaSlicer v2.5.0 reference is `src/libslic3r/FilamentMixer.cpp` at commit `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

Native calls `std::stod(token)` at **lines 710–712**. Its `catch (...)` at **lines 717–719** formats `invalid ratio "TOKEN"` and returns failure. Under the pinned libstdc++/glibc behavior, `std::stod` delegates to `strtod`; when `strtod` sets `ERANGE`, `stod` throws `std::out_of_range`, which reaches that catch. In this slice, that means:

- an overflowing nonzero decimal token whose result is `+inf` or `-inf`; or
- an underflowing nonzero decimal token whose result is subnormal or `0`.

The diagnostic preserves the original token. The first definite token error still wins, and the ratio count is checked only after all tokens convert successfully. Empty fields, invalid prefixes, positivity, component-reference aggregation, same-key joins, and sorted outer ordering remain as specified by the prior ratio slices.

## Platform-independent Rust rule

Do not call libc, inspect `errno`, or reproduce host `strtod` behavior. After the existing decimal-prefix scanner produces the supported prefix and Rust parses it as `f64`, classify the same ERANGE-equivalent cases directly:

```text
if parsed.is_infinite()
   or (token has a nonzero decimal significand
       and (parsed.is_subnormal() or parsed == 0.0)):
    invalid ratio "TOKEN"
```

The nonzero test is on the decimal significand, not exponent digits: `-0e+99tail` remains an exact zero and follows the existing `ratio must be positive` rule. The result is therefore identical on every Ares target and does not depend on platform libc. A finite normal result, including `f64::MIN_POSITIVE`, continues to positivity and count checks without a hard-coded minimum-normal threshold.

The Native control `2.2250738585072013e-308` rounds to `DBL_MIN` (`2.2250738585072014e-308`) in binary64, so its parsed result is normal rather than subnormal and it is **not** an underflow for this rule. Both that control and the exact minimum-normal spelling print in the pinned lanes and Ares.

Leave nonfinite spellings (`nan`, `inf`), hexadecimal forms, locale-dependent or non-ASCII text, embedded NUL, and runtime ratio parsing deferred. Do not change the gradient parser, importer, normalization, metadata sizing, admission, or runtime.

## CLI witnesses

Use complete three-slot Cartesian `alternating.3mf` with `filament_is_mixed=[0,0,1]`, slot 3 components `1,2`, and the ratio wires below. Each rejection must compare full Native stderr, including the header's trailing space and final newline, status `238`, `result.json` `return_code: -18` and the standard error text, and no G-code:

| Ratio wire | Expected detail |
| --- | --- |
| `1,1e309` | `invalid ratio "1e309"` |
| `1,-1e309` | `invalid ratio "-1e309"` |
| `1,1e-400` | `invalid ratio "1e-400"` |
| `1,1e-310` | `invalid ratio "1e-310"` |

Controls `1,2.2250738585072014e-308` and `1,2.2250738585072013e-308` print and remain wire-preserving. These controls establish that no minimum-normal threshold is added. No Native runtime/toolpath parity claim is made.
