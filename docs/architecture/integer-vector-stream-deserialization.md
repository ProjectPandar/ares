# Integer-vector stream deserialization

## Upstream owner

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/Config.hpp:1116–1136`, defines element extraction in
`ConfigOptionIntsTempl::deserialize`. Both `ConfigOptionInts` and
`ConfigOptionIntsNullable` use this template (`Config.hpp:1154–1155`).
`PrintConfig.cpp:1592,5686` register `overhang_fan_speed` and
`additional_cooling_fan_speed` as `coInts`.

`ConfigBase::load_from_json` passes JSON strings directly to `set_deserialize`
(`Config.cpp:985–987`). It joins JSON string-array elements with commas for
these kinds before the same dispatch (`Config.cpp:886–920,1007–1058`). Thus
`"75%"` and `["40%"]` each carry one integer element. `%` is unconsumed text,
not a percentage conversion. Upstream serializes the elements as `75` and
`40` (`Config.hpp:1093–1103,1140–1147`).

## Rust boundary

Port the shared element extraction for `OptionValueKind::Ints` and
`OptionValueKind::IntsNullable` at `crates/ares-core/src/options/`'s registered
wire decode boundary: `json_deserialize.rs::decode` joins the JSON input and
`model_config_deserialize/wire.rs::decode` currently splits both kinds and
hands their unmodified tokens to the strict integer type. The vector path
must pass the parsed values on to the typed builder and any loaded-config
view used for validation or export, so those paths do not parse or emit the
original suffix again. Apply by wire kind, never by option name or JSON shape.

Reuse the stream-extraction logic in `options/decode.rs` where applicable, but
its current integer helper returns zero on overflow. The vector conversion
must distinguish overflow from a failed conversion that writes zero. Do not
change scalar `coInt` behavior, the typed `OrcaInt` Serde contract, or other
wire kinds. Preserve option-specific range validation and existing vector
completion. Legacy scalar dispatch and point deserialization are separate.

## Defined extraction behavior

`ConfigOptionIntsTempl` splits the wire on commas, trims each element, checks
for `nil`, then uses decimal `std::istringstream >> int`. It stores the value
written by extraction even if the stream sets `failbit`.

- Leading whitespace and one optional `+` or `-` are accepted. Read the
  contiguous decimal digits; suffixes such as `%` and `e3` do not scale the
  value. E.g. `" +40% "` yields `40` and `"-17units"` yields `-17`.
- Nonempty input whose numeric facet cannot form a number (e.g. `"text"` or
  `"+"`) writes zero and sets `failbit`. An out-of-range decimal prefix instead
  writes the corresponding signed 32-bit endpoint and sets `failbit`. Use the
  written value without wrapping or defaulting overflow to zero. `INT_MAX`
  is also the upstream nil sentinel; it cannot be emitted as an ordinary
  integer by Native's vector serializer (`Config.hpp:1081–1085,1140–1147`).
- Trimmed literal `nil` is accepted only by the nullable alias, distinctly
  from numeric extraction. Do not change how typed placeholders are handled
  outside the Orca wire decoder.
- An empty wire has no elements, and a trailing comma does not create an
  additional token. An empty interior token, or a whitespace-only element
  after trimming, fails before extraction writes the local `int`. Native then
  reads an uninitialized value; reject that token rather than porting undefined
  behavior. Do not silently drop it or turn it into zero or `nil`.

## Verification

Use the public CLI to replay the same stock mirror machine, process and
filament paths with the same cube input in each Native lane. Keep the stock
mirror's process override unchanged. Record the option's emitted value and
compare complete ordered G-code bytes, with only the existing generator
identity/date line normalized. Do not ignore any other differences.

| Stock machine and filament | Authored value | Native footer |
| --- | --- | --- |
| Sovol SV08 MAX 0.2 nozzle, Generic PLA @Sovol SV08 MAX | `additional_cooling_fan_speed: "75%"` | `75` |
| Vzbot 235 AWD 0.4 nozzle, Generic ABS @Vzbot | inherited `overhang_fan_speed: ["40%"]` | `40` |
| Sovol SV08 0.2 nozzle, Generic PLA @Sovol SV08 0.2 nozzle | `overhang_fan_speed: ["100"]` | `100` |

Run the official and seeded Native comparisons independently. Before the
change, both witnesses fail at integer deserialization in Ares; the plain
integer control already matches the whole file in both lanes. Afterward all
three must match the whole file in both lanes. The public regression should
also exercise signed, whitespace-padded and suffixed elements, as well as a
nullable vector with a defined `nil` slot, through the same registered wire
boundary. Do not use undefined Native inputs as parity expectations.
