# Saved-project export retained refresh

## Contract

For a saved BBL-family 3MF passed to positional `--export-3mf`, `--uptodate` refreshes retained machine, process, and filament presets before the archive settings are written. Explicit `--load-settings` and `--load-filaments` values keep their replacement precedence. With one explicit filament replacement, each unlisted retained filament slot receives its current system preset. The export route uses the same retained refresh composition as the saved slicing route.

The behavior applies to omission, explicit replacement, partial refresh, and full refresh. It preserves the archive member and result-report behavior already covered by saved-project export. Known baseline archive-member differences between Native and Ares remain outside the cross-engine assertion. The premise-specific checks compare refreshed `Metadata/project_settings.config` values and elapsed-normalized `result.json`.

## Native boundary

Pinned OrcaSlicer v2.5.0 is `/home/indexyz/ares-coord/orca-source-250` at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `src/OrcaSlicer.cpp:2539–2817` reads `--uptodate` and `--uptodate-settings`, validates refresh files, and inserts current system filament presets into every retained slot that explicit `--load-filaments` does not replace.
- `src/OrcaSlicer.cpp:3510–3578` merges loaded and refreshed filament entries while preserving explicit replacement precedence.
- `src/OrcaSlicer.cpp:8081–8086` exports the prepared project through `export_project`.
- `src/OrcaSlicer.cpp:8393–8405` passes the prepared configuration to `store_bbs_3mf`.

## Ares boundary

The positional CLI entry point is `crates/ares-cli/src/export_3mf.rs`. Its saved-project branch calls `CliUnsliced3mf::export` in `crates/ares-core/src/project/export/saved_presets.rs`. That function composes explicit presets through `project_for_3mf_export` in `crates/ares-core/src/profiles/load_settings/project.rs` and currently constructs `SelectedProfile` with `retained_refresh: None`.

The export route passes the existing CLI `NativeRefreshPresets` into saved project composition. `SelectedProfile` carries the same `ProjectPresetRefresh` used for slicing, and the archive writer serializes the resulting raw settings. This slice covers unsliced saved-project export.

## Verification

The test fixture is a two-slot saved BBL-family 3MF with distinct saved densities and filament G-code. Cases run Native first in official and seeded lanes.

- Omission keeps saved `9.91,9.92`.
- Explicit replacement keeps `9.81,9.92`.
- Partial refresh keeps explicit slot 1 at `9.81` and refreshes slot 2 to `1.32`.
- Full refresh changes both slots to the current system values `1.26,1.32`.

Each test captures the Native result and its control before invoking Ares. Compare exit status, output inventory, archive member order, elapsed-normalized `result.json`, and the refreshed density and filament G-code values in `Metadata/project_settings.config`. Compare the archive members that agree on the base.
