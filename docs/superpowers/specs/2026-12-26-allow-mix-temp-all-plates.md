# Thread `--allow-mix-temp` Through All-Plates Slicing and Export

## Upstream Source Boundary
- `OrcaSlicer/src/OrcaSlicer.cpp:1617-1619`: parse `--allow-mix-temp` (`allow_mix_temp`) once for the CLI run
- `OrcaSlicer/src/OrcaSlicer.cpp:7008`: `print_fff->set_check_multi_filaments_compatibility(!allow_mix_temp)` on every sliced plate regardless of `--slice 0` (all plates), `--slice N` (single plate), or `--export-3mf`

## Ares Destination Boundary
- `crates/ares-core/src/project_slice/streaming.rs`: forward `context.allow_mix_temp()` into `ProjectSource.allow_mix_temp` instead of hardcoding `false`.
- `crates/ares-core/src/project_slice/validated.rs`: forward `context.allow_mix_temp()` into `ProjectSource.allow_mix_temp` instead of hardcoding `false`.
- `crates/ares-core/src/project_slice/source.rs`, `crates/ares-core/src/profiles/entry.rs`, `crates/ares-core/src/profiles/entry/load_settings.rs`, and `crates/ares-core/src/profiles/entry/load_settings/assembly.rs`: forward `context.allow_mix_temp()` into `ProjectSource.allow_mix_temp` on every CLI slicing entrypoint.

## Included Upstream Behavior
- `--allow-mix-temp --slice 0` and `--allow-mix-temp --slice 0 --export-3mf` disable `Print::check_multi_filament_valid` mixed-temperature refusal (`-62`) identically to `--allow-mix-temp --slice 1`.
- Without `--allow-mix-temp`, all-plates slicing still rejects incompatible filament nozzle temperatures with `-62`.

## Deferred Adjacent Behavior
- GUI preference toggle (`Preferences / Control / Slicing / Remove mixed temperature restriction`).
