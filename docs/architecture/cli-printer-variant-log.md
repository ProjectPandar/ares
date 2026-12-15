# Printer variant and ID counts during saved project refresh

OrcaSlicer 2.5.0 resolves retained filament slots first. Once compatibility
checks pass, it resolves the retained printer before the process. An empty
system name, a replacement printer or a loaded machine config skips this
printer lookup (`src/OrcaSlicer.cpp:2793–2817,3000–3004,3167–3200`).
A failed lookup keeps the project values and skips the variant comparison.

`PresetBundle::project_different_keys` includes identity keys even for an empty
difference string (`libslic3r/PresetBundle.cpp:5520–5531`). With a resolved
base, `Preset::load_external_config` overlays project fields on printer defaults
and calls `DynamicPrintConfig::update_non_diff_values_to_base_config`
(`libslic3r/Preset.cpp:1065–1078,1090–1115`). Both printer vectors default to
one entry (`libslic3r/PrintConfig.cpp:6392–6404`).

At `PrintConfig.cpp:12139–12184` an empty current variant vector bypasses both
length checks. Otherwise check the current printer first, then the target.
On the first side with nonempty IDs and unequal counts, log one error and
keep the initial unmapped indices. For four variants and two IDs this writes

```text
update_non_diff_values_to_base_config size of printer_extruder_variant = 4, not equal to size of printer_extruder_id = 2
```

## Rust boundary

Keep the comparison in `ares-core` alongside the existing variant map in
`profiles/project_selection/variants.rs`. Use the original project counts and
the resolved system machine. Surface the counts at the retained printer
lookup in `profiles/load_settings/vendor.rs`, once per saved project. The CLI
refresh callback stands in for the Native preset resolver and orders this
record between filament and process diagnostics. Render it with
`DiagnosticLog::error` in `ares-cli`. Keep default verbosity, redirection and
fatal-only suppression. Preserve preset selection, mapping and output data.

## Verification

Use live Native CLI saves of the two incomplete X2D maps and a complete map.
Compare the full log for selected and all-plate slices, a loaded filament,
missing filament and process vendors, redirected output and a muted run.
Check exits, terminal streams, reports and ordered G-code through the existing
clock and generator comparisons. Check the settings payload and the ordered
refresh record on saved exports. Headless thumbnail diagnostics, other
report differences, explicit update diagnostics, process and filament variant
messages and GUI refresh are outside this printer check.
