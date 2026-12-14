# Absent variant-key completion at the project-settings writers

Source-cited Rust rewrite slice of the upstream absent-key defaults
completion for filament variant options (`PrintConfig.cpp:8931-8941,10153-10161,11402-11457`,
`Preset.cpp:313-372` in OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Destination boundaries in Ares: `crates/ares-core/src/project/raw_settings/filament_variants.rs`
(the shared absent-value helper) and its two writer call sites,
`crates/ares-core/src/project/export/project_settings.rs` (`write_raw` absent branch) and
`crates/ares-core/src/project/settings_export.rs` (`export_loaded_settings` default insert).
Existing Ares scaffolding touched here is a temporary compatibility shell only where it diverges
from the cited upstream completion order; this slice moves those sites onto the upstream rule for
the preset-less case.

## Included behaviour

When a **non-override variant** filament key (`filament_options_with_variant` minus
`is_filament_extruder_override_key`, `PrintConfig.cpp:130-139`) with a full-config default is
**absent** from the raw a project-settings writer receives, the writer emits its definition
default repeated to the variant length V (`filament_extruder_variant` decoded length, or 1 when
absent) — the `extend_default_config_length` sizing (`Preset.cpp:331-368`). Previously these
absent branches emitted a single default element.

Witness: `remaining-filament-variants/all-nil.3mf` sliced project settings —
`filament_pre_cooling_temperature_nc` absent in the input, Native writes `["0"×4]` (V=4),
Ares wrote `["0"]`.

Controls that must stay byte-identical: explicit values are never altered (present keys bypass
the absent branch); the single-filament layout (V=1) emits the same single default as before;
override keys keep the writers' previous handling (nil single on the sliced saved route, absent
when not full-config, registry default otherwise) — see Deferred.

Routes in scope: unsliced 3MF `Metadata/project_settings.config` (saved export and plater save,
both through `write_raw`), sliced 3MF project settings through `write_raw` and through
`export_loaded_settings`. The sliced G-code header/footer is not changed by this slice: typed
values there already take the composed-preset or load-materialization defaults, and the
multi-filament belt G-code cohort (all-nil override line omitted in both lanes) is kept as a
harness control.

Witnesses (existing tracked inputs, both lanes): `remaining-filament-variants/all-nil.3mf`
sliced PS (absent `filament_pre_cooling_temperature_nc` → `0×4`, explicit retract nils
preserved); controls `belt-placement/across.3mf` unsliced PS (single-filament defaults
unchanged), `belt-placement/ir3-v2-single-part-four-slots-slot4.3mf` sliced G-code cohort
(parity in the harness environment).

## Deferred behaviour

- Preset resolution on the CLI direct routes. When the project lacks a key but the selected
  system filament preset resolves by name, Native's composed config supplies the value: nil
  per variant for absent override keys (default-preset nil-ing,
  `PresetBundle.cpp:508-518`), definition defaults sized per filament/variant otherwise.
  Witnesses: the belt-placement multi-filament inputs (Native unsliced PS
  `filament_retract_length_nc = nil×N`, `filament_change_length_nc`/`filament_prime_volume_nc`
  sized ×N, override keys present as `nil×N`; Ares direct route writes the registry defaults
  `10×N`/`10×1`/`60×1` and omits those override keys), and `validation/bbl-toolchange-boundary.3mf`
  (Native preset-supplied `filament_retract_length_nc = 14,14` vs Ares registry `10,10`).
  Upstream path: CLI system-preset resolution and refresh
  (`OrcaSlicer.cpp` `load_project_preset` / `update_full_config`), composed-preset defaults
  (`Preset::normalize_inherits`, `extend_default_config_length` at `Preset.cpp:1944,2354`,
  `update_diff_values_to_child_config` `PrintConfig.cpp:12280-12352`), and the multi-filament
  per-slot rewrite (`PrintConfig.cpp:11862ff,12353ff`). Layout measures alone do not predict
  these values: identically laid out inputs whose preset names do not resolve (Creality/Prusa
  controls in `remaining-filament-variants`) take the full-config defaults, which Ares already
  matches. Ares already implements the composed side (`default_value` nil-ing in
  `profiles/project_refresh/keys.rs`); resolving system presets on the CLI direct routes is a
  separate slice.
- Sliced-3MF PS witnesses for the belt inputs: Ares's sliced archive route currently refuses
  them (`sliced 3MF requires printable instances per object`,
  `project_slice/gcode_emit/archive.rs`), a pre-existing admission gap separate from key
  completion.
