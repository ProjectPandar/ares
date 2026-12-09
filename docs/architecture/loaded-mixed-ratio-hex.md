# Loaded mixed-ratio hexadecimal prefixes and nonpositive special values

This extends [loaded mixed-ratio token validation](loaded-mixed-ratio-tokens.md) and [decimal conversion range validation](loaded-mixed-ratio-conversion-range.md). The reference is OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Native validation and downstream use

`src/libslic3r/FilamentMixer.cpp:701–724` scans comma-delimited tokens using C-locale `std::stod`. The test `!(val > 0.0)` reports `ratio must be positive (got TOKEN)` for NaN, negative infinity, and nonpositive finite values. An accepted token contributes to the count. The diagnostic quotes or reproduces the original token.

Positive infinity passes that test and the separate runtime `val > 0.0` test at `src/libslic3r/FilamentMixer.cpp:413–415`. With the expected number of ratios, normalization at lines 425–428 divides by the sum. An infinite weight divided by the infinite sum produces NaN. At `src/libslic3r/GCode/ToolOrdering.cpp:2301–2308`, the whole-layer path passes this NaN to `snap_to_simple_fraction`, where `(int)std::round(r * q)` at line 2242 has undefined behavior. The sublayer path can feed the NaN to `std::llround` in the first-layer accumulator at line 2723, where it produces a domain error and an unspecified integer result. GUI percent conversion at `src/slic3r/GUI/Plater.cpp:15793–15798` and `src/slic3r/GUI/PublishSettingsDialog.cpp:1582` also calls `std::lround` before narrowing to `int`. That integer narrowing is distinct from the direct floating-to-integer cast in the scheduler. A successful Native CLI run with a positive infinity spelling does not establish a defined contract. Ares continues to report `invalid ratio "TOKEN"` for positive infinity spellings.

## Loaded validation scope

- After ASCII C whitespace and an optional sign, match `nan` and negative `inf` case-insensitively as prefixes. Return the existing nonpositive diagnostic. Prefix suffixes, including a NaN payload, remain in the reported token.
- Match `0x` or `0X` with at least one hexadecimal digit across the integer and fractional parts. A complete `p` or `P` exponent consists of an optional sign and decimal digits. A missing or incomplete exponent uses exponent zero. If the hexadecimal significand contains no digits, the existing decimal scanner handles the original token.
- Exact hexadecimal zero and ordinary finite normal hexadecimal values use their sign for positivity. For a nonzero significand, the supported unbiased leading-bit exponent is `-1022..=1022`. This band guarantees a normal binary64 result, including after rounding. The top binade and the zero/subnormal boundary are deferred with the other hexadecimal conversion extremes. Loaded validation only needs the sign and the count of positive tokens, so it can classify the significand and exponent without evaluating a hexadecimal weight for runtime.
- Keep the first-token diagnostic, ratio count, raw wire and key ordering contracts. Locale-dependent text, non-ASCII, embedded NUL, runtime ratios, and gradient parsing are outside this slice.

## CLI witnesses

Use a complete Cartesian three-slot project with slot 3 mixed from physical slots `1,2`. Positive hex cases `1,0x1p+1`, `1, +0X.8p-1tail`, `1,0x1`, and `1,0x1p+` print and preserve the ratio string in both Native lanes. The single token `0x1p+1` reaches the expected count error. `1,-inf`, `1,nan`, and `1,NaN(payload)tail` report nonpositive with the original token. `1,-0x1p+1`, `1,-0x0p+1`, and `1,0x.p+1` are existing nonpositive controls. Rejections compare exact stderr, status `238`, result code `-18`, the standard error text, and absence of G-code.
