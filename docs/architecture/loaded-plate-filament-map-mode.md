# Loaded plate filament map mode

OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` initializes each plate with `Auto For Flush` in `src/slic3r/GUI/PartPlate.cpp:264`. The importer reads present modes in `src/libslic3r/Format/bbs_3mf.cpp:4674–4682` and applies the saved config over the initialized plate in `PartPlate.cpp:8552`. The getter in `PartPlate.cpp:5782–5788` yields `fmmDefault` if the in-memory key is absent. A loaded plate starts with the constructor's key, so an archive plate record with no mode uses `Auto For Flush`. `PartPlate.cpp:409–420` resolves the plate's concrete mode before consulting the project mode.

Apply that default when reading a saved plate record in `crates/ares-core/src/project/plate_config.rs:72–89`. A supported stored mode overrides the default. The loaded plate's own mode, used by the plater when arranging with nozzle-specific exclusion areas, uses the same rule. A plate without a saved record and its session-time settings keep the existing source handling. Project-wide mode and map values stay available to project-level consumers.

`bbs_3mf.cpp:8507–8510` writes a plate mode when the plate config contains a serializable enum value. Each initialized plate carries one. The shared scene writer in `crates/ares-core/src/project/export/scene.rs:277–311` writes a mode for every exported plate, using `Auto For Flush` when the source metadata has no mode. It preserves a stored concrete mode and existing map metadata. This applies to the core scene export and the plater session save path in `crates/ares-core/src/plater/save.rs:6–35`. The CLI package writer has its own serialization in `crates/ares-core/src/project/export/xml.rs:209–229`.

## Web session effects

A saved no-key plate opened in the web app uses Auto For Flush when sliced from the session. On an H2D this can change filament-to-nozzle assignments and nozzle changes. Arrange uses the loaded plate mode when resolving nozzle-specific exclusion areas. Saving the project writes Auto For Flush on plates whose source metadata has no mode, including newly created session plates. Reopening such a save uses the same default as Orca. An explicit stored mode and map still govern their plate.

The current sidebar reads and edits the global setting through `web/app/src/state/extruders.ts:34–55` and `:93–110`. A global Manual selection can still appear in that sidebar while a loaded plate uses its own Auto For Flush mode. The upstream plate dialog uses the plate setting (`src/slic3r/GUI/Plater.cpp:23269–23330`). Plate-scoped controls and edits belong to the web grouping work.

## Witnesses

- Slice a loaded H2D archive with project Manual map `1,2` and an absent plate mode. Both pinned Native lanes use Auto For Flush, map `2,1`, nozzle map `1,0`, and `NOZZLE_CHANGE_START OF0 NF1 ON1 NN0`. Explicit plate Manual maps `1 1` and `1 2` exercise same-nozzle and cross-nozzle controls. Set the missing X coordinate in the fixture's change-filament move before invoking Native.
- Re-export a supported single-nozzle project with an absent plate mode and inspect plate metadata in `Metadata/model_settings.config`. Both Native export and the shared scene export write Auto For Flush. An explicit Manual mode and map `1` round-trip together.
