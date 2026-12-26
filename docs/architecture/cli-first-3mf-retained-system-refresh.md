# Retained System Preset Refresh on First-3MF Non-Slice Actions

## Upstream Source Boundary

In `OrcaSlicer/src/OrcaSlicer.cpp`, `CLI::run` refreshes a BBL-family 3MF's
retained system printer, process, and filament presets before validating loaded
configuration values or running any action, even when `--load-settings` and
`--load-filaments` are omitted:

- `OrcaSlicer/src/OrcaSlicer.cpp:3167-3200` (`load_project_preset`): fills
  missing/retained system printer, process, and filament columns from the
  installed system preset bundle (or `--uptodate` refresh files).
- `OrcaSlicer/src/OrcaSlicer.cpp:3516-3847,4250-4259`: normalizes per-variant
  filament vectors (such as `fan_max_speed`) against the refreshed
  `filament_self_index` variant layout.
- `OrcaSlicer/src/OrcaSlicer.cpp:4276-4284`: runs `Slic3r::validate` against
  the refreshed configuration before the action loop (`--info`,
  `--inspect-mesh`, `--export-3mf`, `--slice`).

## Rust Destination Boundary

- `crates/ares-cli/src/first_3mf/models.rs` (`take_first_project`):
  - When opening a saved BBL-family 3MF without explicit `--load-settings` or
    `--load-filaments`, load the installed system catalog (when `--uptodate`
    refresh is absent) and compose through `CliPresetProject::into_refreshed_project`
    instead of bypassing retained refresh via `CliPresetProject::into_project`.
- `crates/ares-core/src/profiles/entry/cli_presets/export.rs`
  (`CliPresetProject::into_refreshed_project`):
  - Forward `request.overrides` into `project_for_3mf_export` so CLI config
    overrides remain visible during retained-refresh composition.

## Included vs Deferred Behavior

- **Included**:
  - Retained system catalog and `--uptodate` refresh in `take_first_project` for
    BBL-family saved 3MFs without explicit `--load-*` files, restoring the
    4-column variant-spread `Slic3r::validate` error format on `--info` and
    other non-slice routes.
  - Forwarding `request.overrides` in `CliPresetProject::into_refreshed_project`.
- **Deferred**:
  - Non-BBL saved 3MFs without explicit presets continue to open directly via
    `into_project()` since `load_project_preset` does not populate retained BBL
    system names for them.
