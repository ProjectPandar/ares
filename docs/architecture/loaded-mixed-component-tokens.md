# Loaded mixed component tokens

Extend [loaded mixed component-list structure](loaded-mixed-component-structure.md) to cover token parsing in `crates/ares-core/src/options/validation/loaded/mixed_components.rs`. The reference is pinned OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/libslic3r/FilamentMixer.cpp:652–691,842–875`. Use the existing complete, normalized vectors and check only flagged mixed slots after the `filament_is_mixed` prerequisite. This scope covers ASCII, NUL-free component strings.

## Parsing and diagnostics

1. A wholly empty string still reports `empty component list`. For a nonempty string, read comma-separated tokens in order as `std::getline` does (`:661–667`): a terminal comma does not yield an extra token, but leading and interior empty fields yield `empty component index`. Thus `1,2,` has two tokens, `1,2,,` has an empty third token, and `1,` reaches the singleton check.
2. For each nonempty token, skip leading C whitespace (ASCII space and bytes `0x09`–`0x0D`), accept one optional `+` or `-`, and read the maximal run of ASCII decimal digits. Ignore the suffix after those digits. No digits, or a signed value outside `i64`, reports `invalid component index "TOKEN"` (`:668–677`). A successfully converted value below one reports `component index must be >= 1 (got TOKEN)`. In both messages, `TOKEN` is verbatim, not trimmed, normalized, or re-escaped.
3. For a positive value in range, the conversion to a 32-bit unsigned index is defined modulo `2^32` (`:674`); there is no separate `u32` overflow diagnostic. Use the narrowed nonzero index in all later checks. If a conversion would narrow to zero, defer the slot instead of treating zero as an index. Do not normalize the source string.
4. Stop on the first token error. Only after the whole list parses, apply the existing minimum count and first-duplicate rules (`:680–691`), then the existing references, ratios, and gradient checks. Record a token or structural error under `filament_mixed_components` with the one-based `slot N: ` prefix, skip the dependent checks for that slot, and continue with later slots (`:842–855`). Preserve same-key joins, outer ordering, and unrelated loaded errors.

**Platform rule:** Native's `std::stol` is bounded by signed `long`. In the pinned Linux LP64 lanes this is a signed 64-bit integer. On LLP64 Windows, Native's `long` is signed 32-bit and `std::stol` throws `std::out_of_range` for a numeric prefix above `2^31 - 1` (or below `-2^31`), before the unsigned conversion. Ares follows the pinned Linux LP64 oracle on **every** platform, using signed 64-bit bounds rather than the host `long`. The same input must give the same loaded validation result on Linux, Windows, and other Ares targets.

Wrap-to-zero, locale-specific text, and embedded NUL remain deferred. Leave normalization, import, admission, slot editing, and runtime unchanged. Native's runtime parser uses `std::stoi` (`FilamentMixer.cpp:172–187`); it is not the loaded parser specified here.

## CLI witnesses

Use complete three-slot Cartesian `alternating.3mf` with `filament_is_mixed=[0,0,1]`. The diagnostics below are appended to `filament_mixed_components: slot 3: `.

| Slot 3 input | Expected result |
| --- | --- |
| `1,,2`, with ratio `0`, gradient enabled, and gradient range `0.20,1` | Only `empty component index` |
| `1,1, nope,,0` | `invalid component index " nope"`; the bad token beats both the earlier duplicate and later empty token |
| `1, -02tail,2` | `component index must be >= 1 (got  -02tail)` |
| `1,9223372036854775808,2` | `invalid component index "9223372036854775808"` |
| `1,` | `at least 2 components required (got 1)` |
| `1, +03tail` | `component 3 out of range (max physical filament index is 2)` |
| `1,4294967299` | `component 3 out of range (max physical filament index is 2)` |
| `1,4294967297` | `duplicate component index 1` |

For rejections compare full stderr including the header's trailing space and final newline, Linux status `238`, `result.json` code `-18` and error text `Invalid parameter value(s) included in the 3mf file.`, and no G-code. The controls `1,2,` and ` +01tail, 2` still print, retaining the original component strings in their footer (`;;1,2,` and `;;" +01tail, 2"`). They do not assert runtime toolpath parity.
