# Preserve valid project settings when an option cannot be decoded

## Context

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) accepts some
saved projects after loading only a prefix of the embedded option map.
An array with mixed element types logs an error and breaks the option
loop (`src/libslic3r/Config.cpp:886–895,1052–1058,1151–1155`). A malformed
string-vector wire can leave a cleared or partly filled option before a
typed error (`src/libslic3r/Config.hpp:1225–1229`, `Config.cpp:173–212,618–622,1166–1171`).
The archive member reader records that error but model import can proceed
(`src/libslic3r/Format/bbs_3mf.cpp:2042–2045,2805–2810,9571–9582`).
The cutoff uses sorted JSON keys. For example, a later authored `wall_loops`
of `7` exported as `2` after either malformed option, even though the
same value survived in the valid project. Reversing the serialized member
order did not change that result.

## Decision

By user decision, Ares warns and resets **only** a malformed option in
the embedded project settings when the known option's decoder rejects a
mixed-type array or an invalid `coStrings` wire. The reset uses the
`PrintConfigDef` default and existing `ConfigSubstitution` record.
Preserve every other valid option and continue normal loading. Do not
imitate the sorted-key cutoff, retain a partially decoded vector, or
extend recovery to other failures. This deliberately differs from Native
for these malformed inputs; valid project behavior is unchanged.

## Consequences

For these inputs, parity compares the keys Native actually kept before
the malformed key. The valid counterpart supplies the expected values for
the remaining undamaged keys; the reset itself must match the option
definition default. Assert the substitution warning separately, not as
Native text parity. Do not reduce whole-output comparison for any valid
input. The [rewrite specification](project-settings-malformed-reset.md)
defines the load boundary and verification.
