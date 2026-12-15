# Manual nozzle volumes on a selected plate

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) builds a
per-filament volume map when the CLI slices one plate in Manual mode.
This explains why the same saved High Flow request on a mixed head can
produce Standard with `--slice 1` and High Flow with `--slice 0`.

## Input to grouping

`src/OrcaSlicer.cpp:3336–3339,6522–6527,6724–6736,6819–6838` requires a
nonzero plate selector, multiple physical extruders and at least one
`extruder_max_nozzle_count` above one excluding the nullable sentinel.
The last condition applies to the printer even when the filament uses a
single-nozzle head. Manual mode builds the map whether or not the caller
supplies `--nozzle-volume-type`.

1. Resolve the one-based head assignments from `--filament-map` or the
   effective plate map (`OrcaSlicer.cpp:6768–6812`).
2. Start with CLI head types or Standard for every head. The saved nominal
   types remain available to the grouping engine. A head with multiple
   distinct volume keys in `extruder_nozzle_stats` acts as Hybrid, including
   keys with zero counts (`OrcaSlicer.cpp:3417–3431,6842–6852`,
   `libslic3r/PrintConfig.cpp:940–972`).
3. Start the volume list from `--filament-volume-map` if supplied. Resize
   it to the filament count, truncating excess entries and padding with
   Standard. For each mapped filament with a valid head, a fixed type
   replaces the entry and Hybrid preserves it. Apply this list over the
   plate settings (`OrcaSlicer.cpp:6853–6871,6924–6926`).

In `crates/ares-core/src/project/plate_config.rs`, keep this work in
`apply_cli_filament_maps` and reuse `NozzleInventory` and the existing
raw and typed map writes. The resulting list constrains the Manual solver
(`libslic3r/GCode/ToolOrdering.cpp:1628–1638,1824–1827`,
`libslic3r/FilamentGroup.cpp:1379–1405`). Used filaments receive the
solver's applied maps (`ToolOrdering.cpp:3075–3091`).

Keep [all-plate Manual grouping](h2c-manual-hybrid-grouping.md), Auto
modes, [Nozzle Manual admission](nozzle-manual-cli-admission.md), map
mode selection and non-CLI slicing unchanged.

## CLI comparisons

Compare all ordered G-code bytes except the generator line against live
OrcaSlicer with `--slice 1`. On `h2c-manual-hybrid/mixed-high-flow.3mf`,
the following choices exercise both heads of the same printer.

| Additional arguments | Head | Nozzle | Volume |
|---|---|---|---|
| None | 2 | 1 | Standard |
| `--filament-volume-map 1,0` | 2 | 4 | High Flow |
| `--filament-map 1 --filament-volume-map 1` | 1 | 0 | Standard |
| `--filament-volume-map 1` | 2 | 4 | High Flow |
| `--filament-volume-map 0` | 2 | 1 | Standard |

Also compare `h2c-manual-hybrid/mixed-standard.3mf` and the Auto For
Flush control `h2c-auto-flush-hybrid/right-3-3.3mf` without overrides.
Both use head 2, nozzle 1 and Standard volume.
