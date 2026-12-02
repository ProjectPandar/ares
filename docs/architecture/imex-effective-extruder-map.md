# Apply the effective IMEX physical extruder map

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/PrintApply.cpp:1413–1422,1468–1494`: `Print::apply` gets the
logical extruder count from `nozzle_diameter`, not the variant-slot count in
`printer_extruder_id`. Only for IMEX, it applies the effective physical map and
retains the same value in the original full-config snapshot used for selector
write-back. `IMEXHelpers.cpp:52–63` preserves an authored map when its length
matches a positive logical nozzle count. Otherwise it derives a zero-based
identity of length `max(nozzle_count, 1)`. Non-IMEX maps are left untouched,
including the singleton `[0]` on multi-nozzle printers.

`GCode.cpp:8272–8274,8369–8380` serializes the applied full config. The stock
Xplorer projects supply `[0]`; Native exports `0,1` on two-head machines and
`0,1,2,3` on four-head machines. Ares currently exports the incoming singleton.
The executable G-code already matches for these single-object, single-tool
stock slices.

## Ares boundary and scope

Apply the rule to `ProjectSettings.printer.gcode.physical_extruder_map` during
`crates/ares-core/src/options/project_variants.rs::materialize_project_variants`,
the existing Print-apply boundary called by `project/effective_config/phases.rs`.
Use the logical nozzle count and retain the effective value in both the applied
settings and the existing filament-variant checkpoint. This keeps the value
through later configuration refreshes. The existing `ProjectConfigViews` then
supplies the same map to runtime G-code consumers and to `write_config_block` via
`views.full`; do not add a separate map or derive it in `config_export/full_config.rs`.

This slice covers applying and retaining the map only. Raw project settings,
stock profiles, serializers, and non-IMEX behavior are unchanged. Defer the
preset-bundle overload in `IMEXHelpers.cpp`, IMEX head/mode selection, and
multi-tool execution parity. Do not change map-entry interpretation or add
validation beyond the upstream length rule.

## Parity cases

Run public slicing cases in `orca_parity` against official and seeded Native.
Compare complete G-code with the existing comparator, including the config block.
Use the pinned stock presets and a synthetic cube for the stock cases:

| Input | Expected applied map |
|---|---|
| Stock Xplorer Dual Gantry and IDEX, 0.4 mm, incoming `[0]` | `0,1` |
| Stock Xplorer IQEX, 0.4 mm, incoming `[0]` | `0,1,2,3` |
| IMEX with a length-matched authored nonidentity map | Authored order unchanged |
| Non-IMEX with multiple nozzles and incoming `[0]` | `0` |
