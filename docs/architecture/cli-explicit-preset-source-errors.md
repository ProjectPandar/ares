# CLI errors for unsupported explicit preset sources

## Upstream boundary

References are to OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). `src/libslic3r/Config.cpp:965–966` reads the `from` field as metadata. `src/OrcaSlicer.cpp:2223–2230` accepts only `system`, `User`, and `user` before branching on preset kind. An explicit `"System"` or `""` is rejected by the same check. The loaded-settings and loaded-filaments loops record the error before plate selection and exit (`src/OrcaSlicer.cpp:2280–2286,2420–2427`). `CLI_CONFIG_FILE_ERROR` is `-5` (`src/libslic3r/Utils.hpp:47`), exposed as process status `251` on POSIX.

## Ares boundary

Classify the existing unsupported explicit `from` check in `crates/ares-core/src/profiles/load_settings.rs::parse_file` as `SliceError::InvalidPresetFile`, not `InvalidInput`. This check is shared by machine, process, and filament files. The generic input error currently preserves the rejection but bypasses the native result family. Reuse `crates/ares-cli/src/failure/mapping.rs::slice_error_to_failure` and `CliFailure::config_file_error` for the exit and report. Core still returns a typed error and does not perform I/O.

Keep the accepted values, the handling of an omitted `from` field, and the ordering of existing checks. Do not change JSON parsing, preset kind validation, inheritance, or other uses of `InvalidInput`. The diagnostic must continue to identify the offending file and value. Matching CLI-specific diagnostic prefixes is outside this slice.

## Public CLI checks

Use a 20 mm cube with these preset sets and the original profile layout. Retain adjacent vendor manifests and inherited files so the rejection comes from the named preset's source check, not a missing parent.

| Printer | Rejected preset | Explicit `from` |
| --- | --- | --- |
| Flashforge Adventurer 4 Series 0.3 Nozzle | Process `0.13mm Standard @Flashforge AD4 0.3 Nozzle` | `System` |
| SeeMeCNC Artemis 0.4 nozzle | Machine `SeeMeCNC_Artemis_0_4mm.json` | `System` |
| Thinker X400 0.4 nozzle | Process `0.20mm Standard @Thinker X400` | Empty string |

Run the same explicit inputs through Official and Seeded Native and through Ares. Require status `251` on Linux, the named file and value in the rejection, and no G-code. Compare `result.json` with the existing wall-clock normalization. Require `return_code = -5`, `plate_index = 0`, no sliced plates, and the existing config-file error message. Keep `cli_filament_support_palette_mismatch_matches_native` as an unchanged control for an error that already uses this result family.
