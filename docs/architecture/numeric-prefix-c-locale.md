# Numeric prefix parsing: C-locale whitespace and overflow

## Status

Specification only. This document authorizes a later test-first implementation; it does not change decoding behavior, public option schemas, or validation policy.

## Problem

Orca's numeric option readers use `std::istringstream >> double`. Ares's shared prefix reader currently uses Rust `str::trim()` and `parse::<f64>()`:

- `crates/ares-core/src/options/decode.rs:30–69` trims Unicode whitespace and returns the parsed value with `unwrap_or(0.0)`.
- `crates/ares-core/src/options/model_config_deserialize/wire.rs:66–71` uses the same Unicode-aware trim in `split_flat` before vector-element decoding.
- Loaded profile JSON also has a typed serde route through `crates/ares-core/src/options/config_types/scalar.rs`: `OrcaFloat`, `Percent`, and `FloatOrPercent` parse string tokens in their `visit_str` implementations. These visitors must use the same shared C-locale prefix semantics; they must not independently call Unicode `trim()` and complete `parse::<f64>()`.
- Nullable vector JSON strings reach `crates/ares-core/src/options/config_types/nullable_vector.rs`, which delegates their wire text to the shared `wire::decode` path. For `FloatsOrPercents`, that path must retain the unchecked vector rule (saturated finite value on overflow and zero on failed extraction) before deserializing nullable elements.

For an overflowing prefix such as `1e999`, Rust parsing succeeds with positive infinity (and `-1e999` with negative infinity); the fallback at `decode.rs:69` is only for parse errors. Native's stream extraction instead stores the finite saturated bound and sets `failbit`.

For a token surrounded by U+00A0 NO-BREAK SPACE, C-locale stream extraction does not skip the non-ASCII whitespace. Ares currently removes it before extraction, so the numeric prefix is accepted when Native does not consume it.

## Native contract

The pinned Orca source is `OrcaSlicer/src/libslic3r/Config.hpp` at the Orca 2.5.0 revision used by parity:

- `ConfigOptionFloat::deserialize`: lines `847–853` — `std::istringstream`, `operator>> double`, reject when `iss.fail()`.
- `ConfigOptionFloatsTempl::deserialize`: lines `941–954` — `boost::trim`, then `operator>> double`; the extracted value is pushed without checking `iss.fail()`.
- `ConfigOptionPercent::deserialize`: lines `1266–1272` — checked stream extraction, with an optional trailing percent sign.
- `ConfigOptionFloatOrPercent::deserialize`: lines `1384–1391` — checked stream extraction, with percent detection after extraction.
- `ConfigOptionFloatsOrPercentsTempl::deserialize`: lines `1461–1475` — `boost::trim`, then unchecked stream extraction for each value and percent detection.

When a floating prefix overflows, the pinned libstdc++ `std::num_get` writes `±DBL_MAX` to the extraction destination **and** sets `failbit`. Preserve both results in the shared reader: a saturated value is not a successful extraction. Checked scalar deserializers (`Float`, `Percent`, and `FloatOrPercent`) reject the token before assigning the option. Only unchecked vector element readers ignore the failure and store `±DBL_MAX`, not infinity or zero. A finite token that rounds to `DBL_MAX` without overflow is not a failure.

The whitespace rule is the C `isspace` set used by the stream locale: ASCII space, tab, line feed, vertical tab, form feed, and carriage return. U+00A0 is not skipped. Do not use Rust's Unicode `trim()` at the numeric stream boundary.

## Scope and caller inventory

The shared prefix behavior is required for these non-nullable public option kinds and their existing callers. The same lexical helper is also used by typed serde scalar visitors and by nullable vector numeric elements when they are read from a loaded-settings JSON wire string; those routes preserve their existing checked/unchecked and nullable container behavior while correcting the numeric prefix boundary.

| OptionValueKind | Ares caller | Native family | Required behavior |
|---|---|---|---|
| `Float` | `scalar_float` and typed `OrcaFloat` visitor | checked `ConfigOptionFloat` | reject on overflow without storing a value; NBSP is not skipped |
| `Floats` | `float_element` (`:88–90`) and sequence arm (`:276–278`) | unchecked `ConfigOptionFloatsTempl<false>` | retain `±DBL_MAX` on overflow; NBSP remains part of the token and therefore does not become a parsed numeric prefix |
| `Percent` | `scalar_percent` (`:120–123`) and scalar arm (`:227`) | checked `ConfigOptionPercent` | preserve checked failure and percent suffix handling |
| `Percents` | `percent_vector_element` (`:94–96`) and sequence arm (`:279–282`) | unchecked `ConfigOptionPercentsTempl<false>` | retain the vector extraction result and percent handling while using C-locale whitespace |
| `FloatOrPercent` | `scalar_float` plus scalar arm (`:228–237`) | checked `ConfigOptionFloatOrPercent` | preserve checked failure and the existing percent flag rule |
| `FloatsOrPercents` | `float_element` plus sequence arm (`:262–274`) | unchecked `ConfigOptionFloatsOrPercentsTempl<false>` | retain saturated overflow and percent handling; NBSP must not be stripped |

Nullable containers remain out of scope for changes to nil representation, nullable dispatch, and current nil handling. Their numeric wire elements still use the Native family already established for the corresponding option: nullable float/percent vectors retain their existing nullable paths, while a nullable float-or-percent vector's non-nil elements follow Native's unchecked vector extraction (including finite saturation and zero on failed extraction). Do not make a broad `split_flat` change that silently changes nonnumeric vector kinds; keep nullable arms and nil handling stable while giving the six non-nullable numeric kinds and the loaded-settings typed scalar/vector routes the corrected C-locale boundary.

Malformed-prefix behavior also remains unchanged. An absent numeric prefix, an exponent marker without exponent digits, and the existing scalar/vector distinction must continue to follow the current `extracted`/`failbit` behavior. Do not turn malformed input into a successful finite value, and do not change `nil` handling.

## Public witness and controls

The accepted premise witness is the public CLI/config matrix in both Native lanes and the Ares CLI lane. The focused rows are:

1. **Overflow:** `small_support_perimeter_speed` (`FloatsOrPercents`) authored as `1e999%`. Native succeeds and emits `; small_support_perimeter_speed = 1.79769e+308%`; Ares differs instead of retaining the finite saturated value.
2. **Non-ASCII whitespace:** the same option authored as `\u00a01.25\u00a0%`. Native emits `; small_support_perimeter_speed = 0%`; Ares emits `; small_support_perimeter_speed = 1.25%`.

The focused rows must be retained for both official and seeded lanes. Add one ordinary finite control per non-nullable caller kind, using the kind's valid syntax and a value that is already parity-stable. The controls prove that the change is limited to overflow and whitespace semantics rather than option dispatch, percent recognition, or general G-code generation. Retain nullable `nil` controls as regression guards, but do not change their expected behavior.

The vector witnesses compare serialized config/G-code values. Also author `1e999` for a `Float` key and `1e999%` for a `FloatOrPercent` key that rejects it through the same loaded-settings route. Compare the complete rejection outcome against the live Native CLI in both lanes: exit code, stdout, stderr, `result.json` (including absence), and the output files (including absence of G-code). A later failure after storing the saturated value is not equivalent to rejecting the option at deserialization.

## Non-goals

- Do not change integer parsing, boolean/string grammars, point or point-group parsing, or downstream `stod`/`strtod` consumers.
- Do not change nullable option semantics, `nil` encoding, or range-validation policy.
- Do not introduce a second numeric conversion implementation; centralize the C-locale prefix behavior at the existing decoder seam.
- Do not normalize Unicode whitespace into ASCII whitespace. The parity behavior is that U+00A0 remains unconsumed.

## Verification order

Run the scalar overflow witnesses before implementing the overflow-status fix. After the fix, rerun those witnesses along with the existing vector overflow/NBSP cases and finite controls in the official and seeded lanes. Preserve nullable and malformed-prefix outcomes.
