# Loaded mixed-gradient arity

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) checks each mixed slot after parsing its component list. A parse error stops checks for that slot; a component reference error or ratio error does not (`src/libslic3r/FilamentMixer.cpp:848–882`). When `filament_mixed_gradient` is true, the parsed list must contain exactly two components. Otherwise Native records `filament_mixed_gradient: slot N: gradient requires exactly 2 components` with a one-based slot number (`:882–887`). The flag has no arity effect on an unmixed slot or when false.

Extend `crates/ares-core/src/options/validation/loaded/mixed_components.rs` within its existing complete-slot and well-formed component-list boundary. Check arity only with a complete gradient-flag vector. Add the error under `filament_mixed_gradient` after the per-slot reference and ratio checks, without suppressing either. Join messages for the same key with `; ` in slot order (`FilamentMixer.cpp:748–757`). Use the existing sorted loaded-config error map and retain earlier entries for the same key (`PrintConfig.cpp:12664–12680`); when all three keys are present, stderr orders them as `filament_mixed_components`, `filament_mixed_gradient`, then `filament_mixed_sublayer_ratios`. Do not change array sizing, flag or component token grammar, admission, or runtime mixing.

## Deferred gradient checks

Native follows arity with range validation under `filament_mixed_gradient_range` (`FilamentMixer.cpp:889–894`, `validate_gradient_range_strict` at `:730–745`), then curve validation under `filament_mixed_gradient_curve` (`:896–900`, `parse_gradient_curve` at `:269–313`). These checks continue even when arity fails. Both are deferred: on `99963b2df`, Ares stores these values as strings and has neither parser. The separate linear-gradient runtime branch is not in this base, and its range reader falls back to default endpoints rather than implementing Native's validation diagnostics; it does not parse curves. This change leaves both keys untouched.

## CLI witnesses

Use a Cartesian project with three physical slots and a fourth mixed slot. With slot 4 components `1,2,3`, gradient enabled, and empty ratios, compare the full Native stderr and the exact arity diagnostic above. Require Linux status `238`, `result.json` code `-18` and error text `Invalid parameter value(s) included in the 3mf file.`, and no G-code. Native prints the same project with gradient disabled, or with two components and gradient enabled. Those cases bound the arity check; this is not a claim of active-gradient toolpath parity.

For aggregation, use slot 4 components `1,2,4`, ratio `0`, and gradient enabled. Expect component `4` out of range (physical count `3`), the arity error, then the nonpositive ratio error, in sorted key order. The reference and ratio failures do not suppress arity, and the nonpositive ratio still takes precedence over ratio count.
