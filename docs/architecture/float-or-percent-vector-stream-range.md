# Float-or-percent vectors: stream range and whitespace

## Upstream owner

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/Config.hpp:1457–1478`, defines
`ConfigOptionFloatsOrPercentsTempl<NULLABLE>::deserialize`. The ordinary and
nullable aliases (`Config.hpp:1531–1532`) both use this template. Preset JSON
routes scalar strings directly and joins string arrays before deserialization
(`Config.cpp:985–987,1007–1058`). `PrintConfig.cpp:2735–2745` registers
`small_support_perimeter_speed` as `coFloatsOrPercents`, with a nullable
concrete default but no nullable definition flag. Its magnitude and percent
bit are serialized by `Config.hpp:1490–1503`.

This extends [the vector extraction slice](config-floats-or-percents-vector.md),
which moved the standalone codec off the checked scalar path, but left range
and whitespace semantics deferred. It ports the same non-`nil` extraction to
the typed loading path and corrects the remaining range/whitespace difference in
the standalone codec. It does not introduce a new option or configuration model.

## Defined extraction

1. Split the wire on commas using the existing `std::getline`-equivalent
   boundary: an empty wire has no elements, and a final delimiter alone does
   not add an element. Trim each token with the classic C-locale whitespace
   set: space, horizontal tab, LF, vertical tab, form feed, CR. NBSP is not
   whitespace in this locale.
2. Keep exact `nil` separate from numeric extraction. Native's nullable alias
   appends its sentinel; the nonnullable alias rejects `nil`. Preserve the
   existing Rust nullable token path and the generic codec's rejection of
   `nil`. Do not add nullable registry dispatch or coerce a sentinel to zero.
3. For other nonempty tokens, set the percent bit when `%` is present anywhere
   in the token. Extract a numeric prefix as `double` and retain the value
   written even when the stream sets failbit. In particular:
   - decimal overflow stores signed `DBL_MAX` (LWG 23,
     `[facet.num.get.virtuals]`), not infinity or zero;
   - `1e-999` rounds to zero and a representable subnormal retains its rounded
     value; neither becomes an overflow;
   - ordinary failed numeric extraction writes zero. A token starting with
     NBSP therefore produces zero, still tagged as percent if it contains `%`.
4. Preserve order and the finite stored value; a normalized wire token, if
   used between stages, must round-trip that value without rounding it to the
   serializer's display precision. Leave final `%` and numeric formatting to
   the existing serializers.

An empty interior field or an ASCII-whitespace-only field reaches the stream
sentry before it can write to the uninitialized `double`
(`Config.hpp:1462–1475`). Ares must not manufacture a number from this input,
and Native parity fixtures must not exercise that undefined read. This is
separate from a nonempty NBSP token or an entirely empty vector wire.

## Rust destination

The destination is the registered `OptionValueKind::FloatsOrPercents` path in
`crates/ares-core/src/options/model_config_deserialize/wire.rs` (`decode`,
`validate_lexical`) and its existing consumers:

- `json_deserialize.rs` routes preset and embedded string-form options into
  `wire::decode`. `config_types/nullable_vector.rs::floats_or_percents` and
  `config_types/vector.rs::OrcaFloatOrPercentsNullable` handle typed slots;
  string-form slots must use the union-vector extraction, not the strict
  scalar `FloatOrPercent` conversion on the original token. Preserve explicit
  nil where the current typed alias accepts it, and preserve already typed
  inputs and the serializer contract.
- `decode.rs::decode_config_value` renders the same non-nil values as its
  existing `{value, percent}` objects. Both this arm and typed loading should
  use the defined union-vector extraction, so one cannot accept a token the
  other parses to a different finite value.

The generic Unicode-trimming splitter and scalar conversion acting on raw
vector elements are temporary compatibility boundaries for this kind. Replace
that behavior only for `FloatsOrPercents`. If the existing prefix helper is
reused, isolate C-locale trimming and saturation to the union-vector path;
other `cxx_float_prefix*` consumers and `split_flat` callers must retain their
current behavior. Do not add a public API, option kind, dependency, or FFI.

## Verification

Use the public CLI with the same stock Creality Ender-3 0.4 preset trio and
placed cube in both Native lanes. Support stays disabled so that the slice
observes the stored option in G-code without using an extreme speed. Override
only `small_support_perimeter_speed`. Compare complete ordered output using
only the existing generator-banner normalization. Cover positive and negative
overflow (`1e999%` and `-1e999%`), a value padded with NBSP around the number
(`NBSP + 1.25 + NBSP + %`), and a finite percent or absolute control that
already matches. Retain `1e-999%` as an underflow control. The overflow and NBSP
cases must fail against the unchanged implementation before the fix. Also
verify the public decode/encode path against runtime Native serialization, not
against a stored Native golden, and preserve the existing nullable and scalar
controls. Register tests below an existing parity module without changing the
parity test root.

The numeric range-validation switch at `PrintConfig.cpp:12618–12663` handles
scalar numerics, `coFloats`, `coPercents`, and integer kinds, but not
`coFloatsOrPercents`. In particular, the witness's metadata minimum does not
cause the generic validator to reject its stored negative saturation. There
is no safe later-range-rejection witness through that switch for this slice;
use the successful Native footer to demonstrate the stored value. Do not
enable a speed consumer with an extreme value to force a rejection.

## Deferred

Plain and nullable `coFloats` and `coPercents` (`Config.hpp:932–958,1281–1335`),
checked scalar `coFloat`, `coPercent`, and `coFloatOrPercent`, `coPoints` wire
trimming and saturation, grouped points, and scalar point `sscanf` are separate
reader boundaries. Do not change their interpretation or their output here.
Also defer nullable registry/type migration and the public nil/JSON-null
schema, append/resize/merge policy, range checks, metadata/defaults,
percent arithmetic, and speed or support algorithms.
