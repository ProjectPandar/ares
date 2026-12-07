# Classify hotend rates as stride-one printer variant options

## Upstream boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`printer_options_with_variant_1` includes `hotend_cooling_rate` and
`hotend_heating_rate` (`src/libslic3r/PrintConfig.cpp:10267–10268`).
`PresetBundle::load_config_file_config` passes the printer's dirty keys to
`Preset::load_external_config` (`PresetBundle.cpp:6325–6328`,
`Preset.cpp:1065–1080,1090–1118`). The latter uses this set to restore
protected vector values by `(variant, extruder ID)` onto the base layout
(`PrintConfig.cpp:12139–12265`). If the preset is loaded with a short rate
vector, `extend_default_config_length` uses the same set to complete it
(`Preset.cpp:313–369,1944`). `get_parameter_size` also uses it to choose one
entry per printer variant (`PrintConfig.cpp:10565–10586`).

## Membership audit

Compared the named string members of all four pinned upstream sets with their
corresponding constants in `crates/ares-core/src/options/registry/key_lists.rs`
at `4bd9712850`, excluding comments and ignoring declaration order. Compared
both set differences, not just counts. This is a source audit, not a test of the
registry's private representation.

| Variant set | `PrintConfig.cpp` declaration | Native / Ares members before fix | Native only | Ares only |
|---|---:|---:|---|---|
| `print_options_with_variant` | 10105 | 45 / 45 | None | None |
| `filament_options_with_variant` | 10153 | 63 / 63 | None | None |
| `printer_options_with_variant_1` | 10239 | 27 / 25 | `hotend_cooling_rate`, `hotend_heating_rate` | None |
| `printer_options_with_variant_2` | 10273 | 16 / 16 | None | None |

After the two additions, all four memberships must agree. Keep one shared set:
`profiles/project_selection/variants.rs` uses it for dirty-key restore;
`profiles/preset_normalization.rs` and `options/extruder_variant.rs` use it for
preset normalization and vector width; `options/parameter_size.rs` uses it for
width queries. Do not add a parallel list or special-case the two option names
in these consumers. The nullable option definitions, parent lookup and saved
variant layout rules are unchanged.

The slice-facing Always retained preset prepass (B81) is a separate issue and
stays deferred. Do not change that composition, CLI refresh policy, filament
scatter, or G-code timing and thermal behavior independently of the shared
classification.

## Verification

Use the pinned Native preset-selection observer and compare complete selected
and edited typed printer configs for direct GUI open and slice-facing Always.
For protected rates saved in `[2,1]` order with an installed parent in `[1,2]`
order, restore both vectors to the parent's order. Exercise the exact and
renamed parent spellings on direct open, and the renamed parent on slice-facing
Always so the separate prepass does not replace the saved layout first. With
rates stored in the parent's order already, keep them; with the keys
unprotected, use the parent's values.
With rates omitted from a loaded two-variant system printer, check both complete
configs and the resulting two default rate entries. Run existing Native-backed
printer variant and hotend rate coverage, including thermal behavior controls,
in both lanes.
