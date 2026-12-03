# Loaded mixed-ratio tokens

Extend [loaded mixed-ratio validation](loaded-mixed-ratio-validation.md) in `crates/ares-core/src/options/validation/loaded/mixed_components.rs`. The reference is pinned OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/libslic3r/FilamentMixer.cpp:694–727,848–883`. Use the existing complete ratio vectors and validate only flagged mixed slots whose component list parsed successfully.

## Parsing and diagnostics

1. A wholly empty ratio string remains valid. Otherwise split on commas as `std::getline` does (`:698–709`): leading and interior empty tokens report `empty ratio value`, and the final delimiter does not create another token. Thus `1,1,` has two tokens and `1,1,,` has an empty third token.
2. For a nonempty token, match C-locale `std::stod` within the supported decimal domain (`:710–719`). Skip leading ASCII C whitespace (space or bytes `0x09`–`0x0D`), then read an optional sign and digits on either or both sides of an optional decimal point, with at least one significand digit total. An optional exponent consists of `e` or `E`, an optional sign, and at least one digit. If the exponent is incomplete, end the prefix at the significand. Ignore everything after the prefix. If there is no prefix, report `invalid ratio "TOKEN"`.
3. Convert the prefix to a binary64 value. This slice covers ordinary finite normal results and exact zero (all significand digits are zero, regardless of the exponent). If the result is not positive, report `ratio must be positive (got TOKEN)`. In both diagnostics, `TOKEN` is verbatim, including whitespace or suffix. Evaluate tokens in list order and stop at the first error, even if a later token would fail for a different reason. Compare the ratio count with the parsed component count only after every token passes (`:722–725`). Keep the existing count diagnostic.

Leave range-sensitive conversion deferred, including overflow, a nonzero significand rounded to zero, subnormals, and conversions rounding to the minimum normal magnitude. Also defer tokens with a hexadecimal or `inf`/`nan` prefix, non-ASCII text, and embedded NUL. Do not report an invalid decimal or a count error for a deferred conversion: if a deferred token is reached before a definite failure, leave the ratio list unchecked. Only ASCII, NUL-free ratio strings are in scope.

A component reference failure does not skip ratios, and a ratio failure does not skip gradient checks (`FilamentMixer.cpp:848–883`). Record the error under `filament_mixed_sublayer_ratios` with `slot N: ` (one-based), keeping same-key joins in slot order (`:748–757`) and sorted outer key precedence (`src/libslic3r/PrintConfig.cpp:12664–12680`). Do not change the gradient parser, metadata sizing, import, admission, or runtime. Leave the original ratio string intact.

## CLI witnesses

Use the three-slot Cartesian `alternating.3mf` with complete vectors, `filament_is_mixed=[0,0,1]`, and slot 3 components `1,2` unless noted. The single-key details below follow `filament_mixed_sublayer_ratios: slot 3: `.

| Slot 3 ratio input | Expected detail |
| --- | --- |
| `,1,1`, `1,,1`, `1,1,,` | `empty ratio value` |
| `1, nope,1`, ` nope,0` | `invalid ratio " nope"` |
| `1, <TAB>,1` | `invalid ratio " <TAB>"` with the literal tab |
| `0, nope` | `ratio must be positive (got 0)` |
| ` -0e+99tail,1` | `ratio must be positive (got  -0e+99tail)` |
| `1,`, `+1e0tail` | `the ratio count must match the component count: expected 2, got 1` |

With components `1,3`, ratio `1, bad,1`, gradient enabled, and gradient range `0.20,1`, require the component reference error, then the gradient-range bounds error, then `filament_mixed_sublayer_ratios: slot 3: invalid ratio " bad"`. Compare full Native stderr including the header's trailing space and final newline, Linux status `238`, `result.json` code `-18` and error text `Invalid parameter value(s) included in the 3mf file.`, and no G-code.

The controls `1,1,`, ` +.5e+0tail, .5`, and `1e,1` print and retain their ratio strings in the footer (the space-prefixed string is quoted). They do not assert runtime toolpath parity. The existing wholly empty ratio test remains a guard.
