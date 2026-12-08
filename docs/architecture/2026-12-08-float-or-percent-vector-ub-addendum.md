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

## Excluded first/sole nil reaching travel feedrate

A nullable `nil` is a defined vector sentinel and remains in scope for footer
serialization when it is not the first active travel value. However, when the
first or sole value of `initial_layer_travel_speed` is `nil`, the selected
travel feedrate is NaN. In the pinned Native run this reaches
`GCodeWriter.cpp:891,994,1182,1214` through `Config.cpp:715–735` and produces
`G1 Z.6 F-9223372036854775.808`, a NaN-to-integer conversion. This is an
upstream UB result, not a parity value to port.

Ares rejects a first-element nil for `initial_layer_travel_speed` at the CLI
boundary with a clear unsupported-UB diagnostic. The exact input is excluded
from parity fixtures. Tail and middle nil elements remain in scope and are
compared through the serialized footer and complete output. `nil` on
`small_perimeter_speed` is also a defined nullable sentinel for this slice;
its config block omits the nil-valued key through the existing
`GCode::append_full_config` `is_nil()` rule at `GCode.cpp:8371–8374`.

## Excluded wholly empty vectors reaching indexed lookup

A detached empty operand contributes zero elements under `std::getline` and
can be combined with concrete occurrences. If the complete override still has
zero elements, `get_at()` asserts that the vector is nonempty. Release builds
compile out the assertion and fall back to `front()` on the empty vector
(`Config.hpp:676–682`), which is undefined behavior. The sampled empty travel
vector emitted `F9000` in both Native lanes, but that is not a parity contract.
Ares rejects a wholly empty override before model or preset I/O and tests
that rejection without invoking Native.

## Consequences

The CLI reuses the element decoder in `options/model_config_deserialize/wire.rs`.
Keep project and preset decoding and motion consumers unchanged. The footer
serializer must preserve `nil` positions in mixed vectors and omit all-nil
vectors without losing the preset dirty column.
