# Preserve valid project settings when an option cannot be decoded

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

A malformed `coStrings` wire (an unterminated quoted token) leaves a
cleared or partly filled option before a typed error
(`Config.hpp:1225-1229`, `Config.cpp:173-212,618-622,1166-1171`). The
archive member reader records that error but model import can proceed
(`Format/bbs_3mf.cpp:2042-2045,2805-2810,9571-9582`).

The cutoff uses sorted JSON keys. For example, a later authored
`wall_loops` of `7` exports as `2` after either malformed option, even
though the same value survives in the valid project.

## Decision

By user decision of 2026-11-28, Ares warns and resets **only** the
malformed option in the embedded project settings when its value is an
array with mixed JSON element types (at any level) or a `coStrings` wire
that cannot be decoded. The reset uses the `PrintConfigDef` default and a
`ConfigSubstitution` record. Every other valid option is preserved and
loading continues. Do not imitate the sorted-key cutoff or retain a
partially decoded vector for these two inputs. This deliberately differs
from Native; valid project behavior is unchanged.

Everything else follows Native: an array of one JSON type other than
string ends the option map at its key, an object value only drops its own
option, and nested uniform string arrays are joined with `#` and validated
by the option deserializer. Presets, embedded in the project or loaded
from a file, follow Native for every malformed value.

## Consequences

For the two reset inputs, parity compares with Native's result for the
valid counterpart; the reset itself must match the option definition
default. Assert the substitution warning separately, not as Native text
parity. For all other rejected values, settings export, slicing output,
exit status and diagnostics match Native. Do not reduce whole-output
comparison for any valid input. The
[rewrite specification](project-settings-malformed-reset.md) defines the
load boundary and verification.
