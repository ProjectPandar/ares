# ARD-0125: Spiral-vase object configuration compatibility

Status: accepted (2026-12-24). Tracking: TODO 347.

## Context

`PartPlateList::notify_instance_update` (`PartPlate.cpp:7327-7334`) checks whether
an object already satisfies the spiral-vase settings with an inline lambda:

```cpp
config.has("ensure_vertical_shell_thickness") &&
config.opt_bool("ensure_vertical_shell_thickness")
```

`ensure_vertical_shell_thickness` is a `coEnum` option (`PrintConfig.cpp:2530`),
not a `coBool`. `DynamicPrintConfig::opt_bool` uses
`option<ConfigOptionBool>()`, which returns `nullptr` for an enum option
(`Config.hpp:2702`), and Native dereferences it. When the first six keys match
and the object owns this key, Native crashes instead of returning a result.

## Decision

Ares treats `ensure_vertical_shell_thickness = ensure_all` as satisfying the
lambda's truthy check. `ensure_all` is the only non-disabled enum value that
keeps the shell-thickness pass enabled; `ensure_modifier` is also enabled in
some contexts but the lambda's single boolean cannot distinguish them, and
`ensure_all` is the value used by the setter tests. The check remains a
required key (an object without the key is incompatible), and the setter never
writes this key, matching `PartPlate::set_vase_mode_related_object_config`
(`PartPlate.cpp:4904-4938`). This is a deliberate Ares interpretation of a
Native crash path, not a claim of byte-for-byte Native parity on that path.
