# Native cutoff for malformed embedded arrays; reset malformed string wires

## Context

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads
embedded project settings and standalone presets through
`ConfigBase::load_from_json`. Its `parse_str_arr` accepts only strings or
recursively uniform arrays of strings; integer/float pairs share the
JSON type name "number" but still fail the second string-only pass.
A rejected array logs `invalid json array for <key>` and `break`s the
option loop (`src/libslic3r/Config.cpp:886-927,1048-1058`); all options
with sorted keys after that key keep their defaults, with no
`config_value_substituted` warning. An object as a value is a different
case: it logs `invalid json type for <key>` and the loop continues
(`:1060-1063`). Homogeneous nested string arrays are joined with `#`
before the option deserializer decides whether the joined token is valid
(`:899-921,1052-1058`).

A malformed `coStrings` wire (an unterminated quoted token) instead
leaves a cleared or partly filled option before a typed error
(`Config.hpp:1225-1229`, `Config.cpp:173-212,618-622,1166-1171`). The
archive member reader records that error but model import can proceed
(`Format/bbs_3mf.cpp:2042-2045,2805-2810,9571-9582`).

## Decision

For a rejected JSON array, Ares follows Native: stop reading the option
map at the first invalid array, discard all sorted keys after that key,
keep the keys before it, and record no substitution. The same rule lives
in the one shared embedded reader used by project settings and
standalone printer/process/filament presets; no per-route mixed-array
reset remains. Nested uniform string arrays are joined with `#` and then
validated by the option deserializer. An object value logs its type
error and continues without breaking the loop.

For a malformed `coStrings` wire, Ares keeps the existing deliberate
recovery: warn and reset that option to its `PrintConfigDef` default
using `ConfigSubstitution`, preserve later options. This remains a
documented difference from Native; valid input behavior is unchanged.

## Consequences

For rejected arrays, complete settings export, slicing output, exit
status, and diagnostics match Native's sorted-key cutoff; the earlier
array key and all later keys use their normal defaults and no warning
appears. The shared reader has one array rule for project and preset
JSON. Tests cover primitive and nested mixed arrays, number pairs,
number/boolean-only arrays, object values, and all three preset kinds.
The [rewrite specification](project-settings-malformed-reset.md) records
the remaining malformed-string recovery and verification boundary.
