# Force all-plate arrangement after an unchanged-bed refresh

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) decides bed translation before reading the explicit arrange option (`OrcaSlicer.cpp:4418–4444,5051–5066`). `--arrange 1` sets `need_arrange` even when refresh leaves the printable bed unchanged. With `--slice 0`, the global branch collects unlocked instances, packs them and rebuilds plate membership (`:5619–5621,5688–5727,6011–6013,6089–6093`; `src/libslic3r/Arrange.cpp:1300–1337`).

In Ares, classify verified equal rectangular CLI beds separately from growth in `SavedCliBed::recenter`. The unchanged case keeps the saved printable dimensions, zero origin, printer belt mode and exclusion geometry, without extruder-specific printable areas. Pass that outcome through `ProjectPresetRefresh::load` and `ProjectInput::load`. In `load_project_source`, the already-forced all-plate retained refresh can use `arrange_cli_saved_project` on either growth or verified equality, after refresh and before plate views are selected. Growth retains its existing translation; equality adds no translation. The existing embedded and selected-plate branches stay unchanged.

The prior false growth result is not proof of equality: missing or unsupported geometry, shrink, and changed exclusions keep their existing handling. This change adds no input refusal and does not affect disabled or omitted arrange, tower vectors, or failure reporting.

The fitting two-plate Ender-3 witness refreshes flat presets without changing its 220 × 220 × 250 mm printable volume. Native emits one plate under `--arrange 1` and two under `--arrange 0` or omission. Check inventory and complete normalized G-code and reports in both lanes. Retain the existing larger-bed arrangement regressions.
