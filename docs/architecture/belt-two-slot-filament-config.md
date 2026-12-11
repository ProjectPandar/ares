# Belt two-slot filament config normalization

## Decision

Reuse the existing generic filament materialization path for the belt two-slot witness. The change must size every per-filament vector to the configured filament count and derive `filament_self_index` through the shared project-variant path. It must not add key-specific output rewrites.

## Native source boundary

Pinned Native OrcaSlicer is `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

Native builds the config block from `print.full_print_config()` in `src/libslic3r/GCode.cpp:8272–8284` and serializes the resulting applied values at `8368–8381`. `Print::apply` normalizes the loaded full config at `src/libslic3r/PrintApply.cpp:1361–1369`, then materializes the filament option set and `filament_self_index` through `update_values_to_printer_extruders_for_multiple_filaments` at `1434–1455`. The process path repeats the materialized full-config update at `src/libslic3r/Print.cpp:4728–4757`.

The belt path changes the applied object entry before export. Native forces belt instances into independent `PrintObject`s at `src/libslic3r/PrintApply.cpp:1958–1959`, computes belt floor and transform state in `src/libslic3r/PrintObject.cpp:4468–4511`, and collects belt layers through `src/libslic3r/GCode.cpp:2314–2510`. The two-slot belt witness exposes the resulting applied filament vectors in the config block.

## Ares boundary

Ares resolves the project through `crates/ares-core/src/project/effective_config/phases.rs:44–69`, which calls `materialize_project_variants`. The shared materializer is `crates/ares-core/src/options/project_variants.rs:31–101`. It materializes filament options and remaps self indices at `77–87` and `178–190` when `resolve_activation` returns an active variant set.

For the IdeaFormer two-slot project, `resolve_activation` returns `None` when the configured extruder variants do not require a printer/process variant expansion. The no-activation branch at `project_variants.rs:45–53` returns the source settings directly. The belt entry therefore reaches G-code export with the raw one-column filament defaults and `filament_self_index=1,1`, while Native's belt apply path publishes two slot values.

The config block is emitted through `crates/ares-core/src/options/config_export/writer.rs:18–41` and `full_config.rs:53–119,151–207,250–253`. This remains the output boundary after the shared materializer is corrected.

## Witnesses

The failing witness is the original `tests/parity/belt-placement/ir3-v2-multipart-two-slots.3mf` with Normal Automatic Grid support enabled, two configured slots, two printable model volumes, and no brim, raft, draft shield, or purge. The existing one-slot multipart support witness is the control. Each focused test runs Native before Ares and compares complete ordered Native, CLI, and public API G-code after removing only the generator banner.

## Scope

This slice covers the shared no-activation materialization path needed for the two-slot belt witness. It preserves existing variant, nozzle, map, annotation, support, and non-belt behavior. It does not add per-key config output logic or change belt geometry.

## Verification sequence

1. Commit this specification.
2. Add the two-slot failing witness and retain the one-slot belt control.
3. Run Official and Seeded failing-first tests with Native before Ares.
4. Make the no-activation branch use the same generic filament vector and self-index materialization.
5. Run final Official and Seeded whole-G-code parity.
6. Run formatting, Native Clippy, WASM, MSVC, hygiene, and the normal hook before filing the review request.

## Single-filament config block

A BBL-family project load overlays the full defaults and composes the selected filament presets (`PresetBundle.cpp` load and full-config construction; the CLI filament merge at `OrcaSlicer.cpp:3510` applies each loaded filament preset per slot). A project load without that composition keeps only its authored keys, with present vectors resized (`Preset.cpp:568-592`). Load-time normalization therefore resizes authored filament vectors at every filament count, and materializes an absent filament vector only from a composed filament preset, never from registry defaults alone; development vectors follow the same has-key condition (`PrintConfig.cpp:11430-11443`). Nullable variant completion takes the full-config default (`PresetBundle.cpp:508-518` nils only default-preset overrides). The single-filament belt config block carries `filament_retract_length_nc` and neither `pellet_flow_coefficient` nor `compatible_process_expression_group`; the two-slot cases keep the composed per-slot lines.
