# H2C Auto For Flush with a zero-count head

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) permits a Standard nozzle-count choice of `0` in `MultiNozzleSync.cpp:124–126`. A zero is admitted when the other head still has a nozzle; `force_no_zero` is set at `:346–350` only when both heads would otherwise become empty. `setExtruderNozzleCount` stores the selected count at `:223–245,360–369`.

The maxima still select the multi-nozzle path (`GCode/ToolOrdering.cpp:1763–1764`). `build_nozzle_groups` (`:1506–1526`) retains the reported zero and `MultiNozzleUtils.cpp:25–40` creates no group for that head, densely numbering the remaining physical nozzles from zero. A sole right-head nozzle therefore has global ID `0`; it must not be remapped to the configured head index. The source checks the complete list for emptiness at `ToolOrdering.cpp:1640–1644`, skips master preference when either head has no physical nozzle at `:1716–1722`, and applies the in-enumeration master penalty only when the master index is within the effective list (`FilamentGroup.cpp:399–401`).

## Ares scope

Remove the zero-count rejection for static Auto For Flush detailed inventories, including plain TPU. Preserve the empty-inventory, Hybrid, dynamic grouping, and no-compatible-nozzle guards. Guard the FilamentGroup penalty before indexing the effective physical-nozzle assignment. Keep the existing dense group builder and no-head master-preference skip; do not add placeholder nozzles or remap a sole right nozzle.

## Witnesses

Use `h2c_auto_flush_one_filament.3mf`, changing only `extruder_nozzle_stats` and running live Native before Ares in Official and Seeded:

- `[Standard#0, Standard#6]`: Native maps the filament to head 2, nozzle 1.
- `[Standard#1, Standard#0]`: Native maps it to head 1, nozzle 0.
- `[Standard#0, Standard#1]`: Native maps it to head 2, nozzle 0, proving dense numbering when only the right head remains.

Compare complete ordered Native/API/CLI output with only the established generator and vendor timestamp normalization. The positive seeded-6 witness remains the control for the same source.

## Plain TPU with an empty head

The nozzle-count dialog does not check filament type before saving a zero (`MultiNozzleSync.cpp:346–369`). Native's dedicated TPU split is limited to the single-nozzle path (`ToolOrdering.cpp:1831–1841`). H2C's maxima `[1,6]` select the multi-nozzle solver even with an empty head. Plain TPU should use the same effective inventory, compatibility checks, and scoring as other filaments.

Set `extruder_nozzle_stats` to `Standard#0;Standard#6` in `h2c_auto_flush_tpu_and_two_pla.3mf`. Native assigns all three filaments to head 2 with nozzle map `2,1,0` and volume map `0,0,0`. Compare the complete ordered file in both live Native lanes and retain the positive seeded-6 TPU control.
