# Type2 tower fitting for a fixed mixed slot

Port the mixed-filament inputs to the pre-slice tower fit from OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` on Ares `3babc85b39cfff5199baa7e5c9a227c2196d3586`. This slice covers a stock Creality Ender-3 0.4 mm profile with a single-extruder multimaterial Type2 tower and one fixed mixed slot.

## Upstream boundary

`OrcaSlicer.cpp` lines 6480–6512 fit the saved tower position before slicing and write the fitted position back to the print config. `PartPlate.cpp` lines 3974–4026 obtain the plate filament IDs with mixed expansion enabled, and lines 3233–3243 expand the logical slot to its physical components. `GCode/WipeTowerEstimate.cpp` lines 86–108 also account for mixed slots passed directly to the footprint estimate. `PartPlate.cpp` lines 4057–4095 use the returned footprint and brim margin to select a printable position.

## Rust boundary

Pass the loaded `filament_is_mixed` and `filament_mixed_components` vectors into the fit's `DynamicPrintConfig` in `crates/ares-core/src/plater/slice_tower_fit.rs::fit_slice_wipe_tower`. The current typed-settings config supplies registry defaults for these keys. Reuse `plater/plate_list/extruders.rs::plate_extruders` to expand the physical components and the existing `Towers` footprint and fit described in [Pre-slice prime tower fit](slice-wipe-tower-fit-spec.md). Scope covers the loaded inputs to this fit. Interactive plater previews, tower planner and emitter changes, and additional tower variants are deferred.

## CLI parity

Use a synthetic cube on logical slot 3 with components `2,1`, ratios `0.73,0.27`, and fixed sublayers enabled. On the 220 mm deep bed, a tower saved at Y 220 mm must fit at Y 173.694 mm and the CLI must exit successfully. Use the same project with the tower disabled at Y 220 mm and with the tower enabled at Y 150 mm as controls. Compare the full ordered G-code in each Native lane with only generator metadata normalized. Before the fix, the rear-edge tower case leaves Ares at Y 220 mm and returns `-102` (Unix exit status `154`).
