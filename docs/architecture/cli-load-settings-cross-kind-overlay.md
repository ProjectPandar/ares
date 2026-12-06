# Cross-kind preset options in direct STL `--load-settings`

This specification follows OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Native overlay

`src/OrcaSlicer.cpp:2205–2257` loads an explicit settings file into a
`DynamicPrintConfig` and normalizes it. The file's `type` selects the machine
or process slot (`:2280–2352`). The CLI can read the printer option
`preferred_orientation` from a process file because the shared config defines
it as `coFloat` (`src/libslic3r/PrintConfig.cpp:1160–1167`).

For explicit replacements, the CLI overlays the machine first (`:3256`) and
then the process (`:3389–3407`). Both call `update_full_config` with
`update_all = true`. The function iterates the keys in the loaded, normalized
config (`:3099–3103`). The copy filter excludes
`compatible_prints`, `compatible_printers`, `model_id`, `inherits`,
`dev_model_name`, `name`, `from`, `type`, `version`, `setting_id`, and
`instantiation` (`:3148–3150`). It copies every remaining option into the full
config (`:3152–3158`) without checking whether that option belongs to the
process or printer group. When both files supply an eligible key, the process
value wins. An omitted process key does not overwrite the machine value.

## Ares destination

`crates/ares-core/src/profiles/fragment.rs:115–134` decodes all typed option
groups, then retains only the payload for the declared file kind. A process
fragment drops its decoded printer options.
`profiles/catalog/compose.rs:224–240` retains those options in the raw
presence map because `profiles/catalog/raw.rs:38–43` admits registered settings
keys for both machine and process files. `profiles/composition.rs:220–233,263–270`
assembles the typed groups from the separate payloads.
`project/domain/profile_input/stl_settings.rs:87–121` uses those composed
settings when no CLI overrides are present, so the printer value can be lost
in the typed config even though the raw map contains it.

Apply Native's machine-then-process overlay at the direct STL composition
seam: `profiles/load_settings.rs::compose_with_project` selects
`profiles/catalog/compose.rs::Catalog::compose_cli_stl`. At that seam, the
typed configuration must reflect the eligible options from the same ordered
machine and process inputs as the raw presence map. Preserve the existing
metadata exclusions and preset identity handling. Apply the rule to all
eligible machine and process options so the existing footer serializer receives
the composed typed values.

## Scope

Include direct STL slicing with explicit machine and process
`--load-settings` files that have no parent (`inherits` omitted or empty).
Inherited and retained presets, `--uptodate`, saved-project and assembly
routes, GUI preset composition and orientation, filament selection and merge
rules, CLI override interactions, export actions, numeric decoding, and
placement are deferred.

## Public CLI comparison

Use a small STL and resolved Creality Ender-3 0.4 nozzle machine, process,
and filament presets. Invoke both engines with identical Native-form
`--slice 0 --arrange 0 --load-settings <machine>;<process> --load-filaments
<filament> --outputdir <dir> <stl>` arguments. Each case changes only which
preset, if any, supplies `preferred_orientation`.

| Case | Machine JSON | Process JSON | Native G-code config value |
| --- | --- | --- | --- |
| Witness | Omitted | `"1.25"` | `1.25` |
| Machine control | `"1.25"` | Omitted | `1.25` |
| Default control | Omitted | Omitted | `0` |

Run all three cases against live Native in both official and seeded lanes.
Require exit status 0, matching parsed `result.json` with `return_code: 0`,
and one nonempty `plate_1.gcode`. Compare the complete ordered G-code bytes
with only the generator banner normalized. Generate the reference at runtime.
The process case currently emits `1.25` in Native and `0` in Ares. Both
controls match after banner normalization. Require all three cases to match
in both lanes after the fix.
