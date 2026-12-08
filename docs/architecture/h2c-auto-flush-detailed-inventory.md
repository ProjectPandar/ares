# H2C Auto For Flush with detailed nozzle inventory

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/slic3r/GUI/Tab.cpp:6512–6523` seeds an empty nozzle inventory on preset load. `Widgets/MultiNozzleSync.cpp:283–305` initializes the count for each head; the H2C Standard seed is `Standard#1;Standard#6`. The right-head count can be edited without changing the configured maximum.

`src/libslic3r/GCode/ToolOrdering.cpp:1763–1764` selects the multi-nozzle path from the configured maxima, not the available counts. `build_nozzle_groups` (`:1506–1526`) uses the parsed count of each non-Hybrid head's selected volume type, or its configured maximum if the head has no parsed inventory. `MultiNozzleUtils.cpp:25–40` expands these effective counts into the physical nozzle list. `ToolOrdering.cpp:1838–1862` passes that list through Auto For Flush and uses it to construct the result. The small-enumeration check uses the size of this list (`FilamentGroup.cpp:955–976`). An effective inventory of one nozzle per head still takes the multi-nozzle path when the configured maxima are `[1,6]`.

## Ares scope

Apply the same per-head inventory interpretation already used for Manual to the two-head static Auto For Flush branch. The effective counts feed both the existing enumeration bound and the physical nozzle-list builder. Preserve master preference, scoring, map write-back, the empty-inventory fallback, and Manual behavior. The first slice covers positive counts with PLA. The plain TPU extension below covers positive counts with a used TPU filament.

## Whole-file witnesses

Use the existing `tests/parity/filament-group-flush-mechanisms/` archives. Replace the seeded-6 rejection assertion with live Native/API/CLI comparisons in Official and Seeded. Change only `extruder_nozzle_stats`:

| Source | Reported counts | Native head / nozzle / volume map |
| --- | --- | --- |
| `h2c_auto_flush_one_filament.3mf` | `Standard#1;Standard#6` | `2` / `1` / `0` |
| Same one-filament archive | `Standard#1;Standard#3` | `2` / `1` / `0` |
| `h2c_auto_flush_four_pla.3mf` | `Standard#1;Standard#1` | `2,2,2,1` / `1,1,1,0` / `0,0,0,0` |

The four-PLA archive leaves the configured maxima `[1,6]` unchanged. Its empty-inventory control maps to nozzles `3,2,1,0`, so the populated case detects a fallback to the maxima. Run live Native first for each case and compare the complete ordered output with only the established generator and vendor timestamp normalization.

## Plain TPU with positive counts

`ToolOrdering.cpp:1824–1841` routes plain TPU through the multi-nozzle Auto For Flush solver when the configured maxima select that path. The same physical and volume restrictions apply to the effective nozzle list. Admit positive detailed counts with a used TPU filament through this path.

Use `h2c_auto_flush_tpu_and_two_pla.3mf`, a Standard H2C 0.6 project with one TPU and two PLA cubes. Change only `extruder_nozzle_stats`. Native uses head map `2,2,1` and volume map `0,0,0` for both `Standard#1;Standard#1` and `Standard#1;Standard#6`. The nozzle maps are `1,1,0` and `2,1,0` respectively. Compare both full exports with live Native in Official and Seeded and retain the empty-inventory TPU control.
