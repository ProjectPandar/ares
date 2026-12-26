# Plugin host admission and metered guest size bounds

This hardens two untrusted-guest admission boundaries in `ares-plugin-host`
under [ARD-0112](ard-0112-plugin-host.md) decisions 5, 8, and 11 (plugin
modules are exempt from the upstream rewrite gate; unattached exports remain
byte-identical).

## Scope and destination

| Contract reference | Included hardening | Rust destination |
| --- | --- | --- |
| [ARD-0112](ard-0112-plugin-host.md) decision 11; [plugin-native-gcode-host.md](plugin-native-gcode-host.md); [plugin-js-meta.md](plugin-js-meta.md) | Enforce a 2 MiB rewritten-module cap (`MAX_METERED_GUEST_BYTES = 2 << 20`) on `Profile::Guest` alongside `Profile::Runner`'s 4 MiB cap (the same 2× raw-to-metered ratio). Check cumulative rewritten size while instrumenting `CodeSection` bodies so call-heavy guests fail before full allocation, validation, or compilation. | `crates/ares-plugin-host/src/metering.rs` |
| [ARD-0112](ard-0112-plugin-host.md) decisions 5 & 8; [plugin-p1-option-overrides.md](plugin-p1-option-overrides.md); [plugin-hot-reload.md](plugin-hot-reload.md); [plugin-worker-hot-reload.md](plugin-worker-hot-reload.md) | Validate `PluginDeclaration` options at admission time (`PluginDeclaration::parse` and `load`): reject duplicate `(scope, key)` entries, non-finite number defaults or bounds, inverted `min > max` ranges, defaults outside `min..=max`, and enum defaults absent from `choices`. | `crates/ares-plugin-host/src/declaration.rs`, `crates/ares-plugin-host/src/lib.rs` |

## Invariants

- Rejecting oversized rewritten guest modules prevents a valid <= 1 MiB guest
  containing dense `call` or `unreachable` instructions from expanding ~24–26×
  into tens of megabytes of instrumented WASM prior to Cranelift or browser
  compilation.
- Rejecting duplicate option keys and invalid option defaults/constraints at
  admission prevents `OptionKeys` from retaining duplicate keys and ensures
  hot-reload replacements (`WatchedGCodeAttachment::capture` and browser
  `ResidentProject::replaceGCodePlugin`) preserve the previously accepted
  revision on invalid candidates instead of overwriting it before selection.
- Deferred / untouched: `Profile::Runner` release digest and 4 MiB cap, fuel
  budgets, memory caps, `ares-core` runtime override resolution, and unattached
  slicing output.

## Verification

1. Add failing-first integration tests in `crates/ares-plugin-host` covering:
   - a valid raw guest module (<= 1 MiB) whose rewritten size exceeds 2 MiB;
   - declarations with duplicate `(scope, key)`, inverted/out-of-range integer
     and number defaults, and enum defaults missing from `choices` across both
     WASM (`load_gcode_plugin`) and JS (`load_js_plugin`);
   - `WatchedGCodeAttachment::capture` preserving the prior
     `AcceptedGCodeRevision` when a hot-reload candidate declaration has an
     invalid default or duplicate key.
2. Implement the metering cap and declaration validation and verify RED -> GREEN
   across `ares-plugin-host`, `ares-core` (`plugin_*`), `ares-cli` (`plugin_*`),
   and all three standalone `plugins/*` sample crates.
