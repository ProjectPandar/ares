# Saved-project arrangement multicolor policy

## Upstream boundary

OrcaSlicer declares `allow_multicolor_oneplate` as a boolean defaulting to true at `src/libslic3r/PrintConfig.cpp:13197-13200`. `CLI::run` reads it at `src/OrcaSlicer.cpp:1670-1676` and assigns it to `ArrangeParams::allow_multi_materials_on_same_plate` in the selected saved-project arrangement path at `:5963-5966`. Arrangement is forced before slicing when the CLI route requests it at `:5343-5347`, and the selected plate is packed before the slice action in the surrounding `:5815-6012` path. `Arrange.cpp:815-831` charges a large placement cost when a new object introduces a material set that cannot share a plate while the policy is false. The failure is reported as `CLI_OBJECT_ARRANGE_FAILED` when the selected item cannot be placed (`OrcaSlicer.cpp:6017-6024`).

The Rust destination is the existing top-level direct saved-project route in `ares-cli/src/direct_project.rs`, `ares-core/src/project_slice/profile_entry.rs`, `project_slice/state.rs`, and `plater/arrange_job`. The route is `ares --slice 1 --arrange 1 --allow-multicolor-oneplate=BOOL --outputdir out project.3mf`. Reuse saved-project loading, arrangement, failure mapping, and the existing G-code sink. Keep assembly input routing separate.

## Included behavior

- Forward the parsed `allow_multicolor_oneplate` value through the saved-project selected-plate arrangement path.
- Preserve Native's true default and explicit `=1` behavior.
- With a saved project containing two objects assigned to distinct filaments, preserve Native's successful one-plate output for `=1`.
- Preserve Native's `=0` auto-arrange failure with exit 235, result return code -21, and no G-code when the material-separated objects cannot share the selected plate.
- Preserve all existing saved-project arrangement rotation behavior, output inventory, reports, standard streams, and failure mapping.

## Deferred behavior

The load-assemble-list calibration-region route is a separate slice. Direct STL export, positional assembly, saved-project refresh routes, multi-plate selection, and `skip-objects`/`clone-objects` are outside this change unless existing callers need the same option container to preserve their defaults.

## Verification

Add failing-first public parity cases for the existing H2C two-object, two-filament saved project. Run Native official first and seeded second, with `=1` as the successful whole-G-code witness and `=0` as the expected Native exit 235 and no-G-code witness. Run Ares only after both Native lanes. Compare successful G-code after established generated-banner normalization, result reports, output inventory, stdout, and stderr. For the failure, compare exit, result return code and error string, output inventory, stdout and stderr, and assert no G-code is published.
