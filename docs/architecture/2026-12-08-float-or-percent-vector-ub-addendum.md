# ARD addendum: FloatsOrPercents CLI upstream UB exclusions

Date: 2026-12-08
Status: accepted for the B85 concrete `FloatsOrPercents` CLI slice

## Boundary

The pinned OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`
`ConfigOptionFloatsOrPercentsTempl::deserialize` is not defined for every
syntactically accepted comma field. Ares ports the defined stream behavior
(prefix extraction, percent-presence detection, zero on non-empty extraction
failure, trailing-delimiter behavior and nullable `nil`) but does not encode
upstream stack state or undefined numeric conversions.

## Excluded leading/interior empty fields

At `src/libslic3r/Config.hpp:1457–1479`, the numeric branch declares
`double value;`, extracts with `std::istringstream >> value`, and appends the
value without checking the stream state. A nonempty vector field that trims to
empty therefore reads an uninitialized double. The exact CLI inputs are
`--initial-layer-travel-speed=,35%` and
`--initial-layer-travel-speed=35%,,25` (and the same shapes for the other
union-vector keys). Native-first official and seeded runs completed, but the
leading values differed between the two Native binaries (`4.63558e-310` versus
`4.9637e-314`), proving that they are not a stable value contract.

These cases are excluded from parity fixtures. Ares rejects empty elements at
the CLI boundary with the decoder's clear `empty Orca float-or-percent vector
element` error. This follows the existing `2026-11-09-float-vector-empty-token-
uninitialized-read.md` ARD, whose same source rule covers `coFloats`.

## Defined nullable elements

An unused `nil` remains in scope for footer serialization and whole-output
comparison, regardless of its vector position. `nil` on
`small_perimeter_speed` is also a defined nullable sentinel; its config block
omits the nil-valued key through the existing `GCode::append_full_config`
`is_nil()` rule at `GCode.cpp:8371–8374`.

## Nullable speeds reaching the shared feedrate conversion

The same upstream UB is reachable through both `initial_layer_travel_speed`
and `internal_bridge_speed`. The former is selected by the travel writer
at `GCodeWriter.cpp:890–892,1211–1215`; the latter is selected by the internal
bridge role at `GCode.cpp:9542–9544` and survives the volumetric cap at
`GCode.cpp:9647–9649`. Both values reach the shared
`GCodeFormatter::emit_axis` conversion in `GCodeWriter.cpp:1683–1705`, where
line 1689 converts the rounded scaled value to `int64_t`. With a selected nil
value, Native emits the undefined `F-9223372036854775.808` word. Both keys
are therefore listed here as upstream-UB exclusions; the undefined Native F
bytes are not Ares parity targets.

Ares handles these reachable nils at the common motion feedrate conversion,
not with a key-specific list. The typed error is specified in
`docs/architecture/2026-12-10-nonfinite-feedrate-error.md`: the CLI reports
slicing failure `-100` (POSIX exit `156`) with the deterministic result report
and does not emit a G-code artifact. Finite controls remain strict whole-G-code
Native comparisons.

## Excluded wholly empty vectors reaching indexed lookup

A detached empty operand contributes zero elements under `std::getline` and
can be combined with concrete occurrences. If the complete override still has
zero elements, `get_at()` asserts that the vector is nonempty. Release builds
compile out the assertion and fall back to `front()` on the empty vector
(`Config.hpp:676–682`), which is undefined behavior. The sampled empty travel
vector emitted `F9000` in both Native lanes, but that is not a parity contract.
Ares rejects a wholly empty override before model or preset I/O and tests
that rejection without invoking Native.

## Shared concrete float and percent vectors

The same `double value; iss >> value; values.push_back(value);` sequence at
`Config.hpp:951–954` is used by `coFloats`, `coFloatsNullable`, `coPercents`,
and `coPercentsNullable` at `:932–958,1015–1016,1281–1335`. A non-empty
field with no numeric prefix is defined stream behavior: `num_get` writes zero
and the vector stores it. Direct-STL `abc` and `x%` therefore become `0` for
coFloats and `0%` for coPercents. The latter reaches the normal
`filament_shrink` range gate (`PrintConfig.cpp:3295–3306`) and exits with the
same setup diagnostic rather than failing CLI lexical intake.

An empty interior field is different. Extraction fails before `num_get`; the
uninitialized local is still pushed. Native-first official and seeded runs
for `101%,,99%` and `1.23,,1.31` accepted the input but produced the prior
numeric value (`101%,101%,99%` and `1.23,1.23,1.31`), demonstrating that this
is not a stable zero contract. Leading and interior empty fields for these
four concrete vector kinds are excluded from parity fixtures. Ares keeps a
typed `empty numeric vector element` refusal and does not emulate the
uninitialized read. A final comma remains defined because `split_terminator`
produces no trailing field.

## Consequences

The CLI reuses the element decoder in `options/model_config_deserialize/wire.rs`.
Keep project and preset decoding and motion consumers unchanged. The footer
serializer must preserve `nil` positions in mixed vectors and omit all-nil
vectors without losing the preset dirty column.
