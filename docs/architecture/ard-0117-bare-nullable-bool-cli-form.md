# ARD-0117: Port the measured bare nullable bool vector CLI result

In `DynamicConfig::read_cli`, the vector branch treats an empty value for a
bool vector as appending one true element (`src/libslic3r/Config.cpp:1879-1881`).
For a nullable bool vector the option's dynamic type is
`ConfigOptionBoolsNullable` (`ConfigOptionBoolsTempl<true>`,
`src/libslic3r/Config.hpp:2067`) while that branch casts the option to
`ConfigOptionBools` (`ConfigOptionBoolsTempl<false>`, `:2066`): unrelated
classes, so the conversion is undefined behaviour in the C++ abstract machine.

**Decision:** the observable result of the bare form — appending a single `1`
element, consuming no following token — is stable and was measured identical
in both pinned execution modes of the upstream binary. Ares therefore ports
the observable result, not the mechanism: the bare nullable bool vector flag
admits an optional `=`-attached operand with a missing-operand default of
`1`, through the existing validated element parser. No cast or type confusion
is reproduced, and any outcome that depends on the invalid conversion beyond
this measured append (for example garbage element reads) remains unported.
Attached operands keep the previously admitted forms, including the `nil`
sentinel.

This supersedes the non-ported note for the bare form in
[cli-direct-print-config-overrides.md](cli-direct-print-config-overrides.md).
