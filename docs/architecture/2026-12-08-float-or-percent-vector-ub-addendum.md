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

Two further nullable speed routes reach the same cast. On the saved-project
route, `--bridge-speed=nil` (`bridge_speed`, coFloats nullable, default `25`,
`PrintConfig.cpp:2043-2055`) makes the internal-bridge role speed NaN through
the default `150%` `internal_bridge_speed` ratio over `bridge_speed`
(`PrintConfig.cpp:2056-2067`, consumer `GCode.cpp:9543`): Native exits `0` and
emits one `G1 F-9223372036854775.808` word on an Internal Bridge move. On both
the saved-project route (embedded settings) and the direct loaded-preset
route, `--outer-wall-speed=nil,55` (`outer_wall_speed`, coFloats nullable,
default `60`, `PrintConfig.cpp:2702-2712`) selects the NaN sentinel for the
first extruder through the outer-wall consumer at `GCode.cpp:9538`: Native
exits `0` and emits the same undefined F word on the Outer wall moves.
No upstream step on these routes turns the nil into a concrete value: the
preset merge and CLI apply copy the option verbatim
(`OrcaSlicer.cpp:4168`, `Config.cpp:484-524`), the region build copies it
again (`PrintApply.cpp:1675`), `get_at` returns the in-range NaN
(`Config.hpp:676-680`), and `set_speed` (`GCodeWriter.cpp:859-868`) only
asserts positivity in debug builds, so the NaN reaches
`GCodeFormatter::emit_axis` and the `GCodeWriter.cpp:1689` cast. Ares refuses
each of these inputs at the shared feedrate conversion with the typed
non-finite error above (exit `156`, no G-code artifact) and does not port the
undefined F bytes; finite controls for both keys remain strict whole-G-code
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
