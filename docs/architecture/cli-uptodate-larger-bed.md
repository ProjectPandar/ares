# Translate a saved CLI plate when preset refresh enlarges its bed

Upstream: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Scope

Port the single-plate `shrink_to_new_bed == 1` branch of `translate_models`
(`OrcaSlicer/src/OrcaSlicer.cpp:4602–4713`) to retained native CLI `--uptodate`
slicing of a BambuStudio-family 3MF. Cover the same printer identity with
positive rectangular bed dimensions, a common zero plate origin, unchanged
height and exclusion, and an increase in width or depth without a decrease
in either. The saved pose keeps its offset from the bed center; the object
is not centered on its own bounds. A tower need not be enabled.

The [equal-size exclusion port](cli-refresh-bed-recentering.md) covers
`shrink_to_new_bed == 2` when the dimensions stay fixed and the exclusion
changes. It uses combined object/tower bounds; this port does not. Ares
already applies the larger-bed center delta for [explicit machine
replacement](d4-shrink-to-new-bed-bed-recentering.md), but the retained
refresh path currently adopts the larger bed without translating the
saved pose or stored tower anchor.

## Upstream rule

1. Read the saved width, depth and height before retained preset refresh
   (`OrcaSlicer.cpp:1899–1909`). `--uptodate` refreshes keys not listed as
   changed (`:2776–2782`); read the effective current bed from the merged
   config (`:4350–4354,4373–4376`). Keep the separate printable-size admission
   for the external machine preset (`:2563–2600`). Use the CLI's integer
   dimensions for comparison and center calculation.
2. When none of the saved dimensions exceeds its current counterpart and
   the current width or depth is larger, select `shrink_to_new_bed = 1`
   (`:4414–4430`). This branch takes precedence over the equal-size
   exclusion test (`:4432–4436`). After loading saved plate data, the CLI
   calls `translate_models` (`:4699–4713`). Although the preceding
   `check_plate_wipe_tower` gathers bounds (`:4539–4597`), the `== 1` arm
   does not use them.
3. `translate_models` computes `old_center = old_origin + (old_width/2,
   old_depth/2)` and `new_center = new_origin + (new_width/2, new_depth/2)`
   (`:4633–4652`). Translate the instances by `new_center − old_center` in
   XY, leaving Z unchanged (`:4680–4681`). In this single-plate case the
   origins coincide, so the delta is `((new_width − old_width)/2,
   (new_depth − old_depth)/2)`. Apply the same plate-zero delta to the
   stored `wipe_tower_x/y` entries when present (`:4648–4649,4683–4691`),
   even when the tower is disabled. Do not change its enablement or angle.
   The CLI then updates the plate size (`:4696`) and later fits a tower
   where applicable (`:6480–6512`).

## Rust destination

Extend `SavedCliBed::recenter` in
`crates/ares-core/src/project/domain/profile_input/recenter.rs`, after the
retained merge in `crates/ares-core/src/profiles/project_refresh.rs`
(`ProjectPresetRefresh::load`). Keep the existing `native_cli_slice`
opt-in, which captures the saved bed before the merge; leave input kinds,
catalog refresh, and settings export unchanged. Extend the current
unchanged-dimensions gate with the scoped larger-bed branch; preserve the
existing equal-size exclusion trigger and combined-bounds path.

Share the existing larger-bed center calculation from
`shrink_to_new_bed_offset` in `project/domain/profile_input.rs` without
rerouting the retained project through `Project::from_3mf_with_profiles`.
Apply the XY delta using `Project::translate_all_instances` and update the
present plate-zero tower coordinates in both raw and typed settings before
the existing fit. Leave explicit machine replacement, printable-size
admission, tower fitting and clearance unchanged.

## Observable checks

Use the retained single-plate Prusa MK3S 0.4 nozzle fixture constructed
from `tests/parity/validation/load-settings-3mf/compatible-input.3mf`
by the existing `cli_uptodate_refresh` helper. Keep the archive, printer
name, process and filament fixed. The two refresh invocations use
`--uptodate --uptodate-settings 'machine.json;process.json'
--uptodate-filaments filament.json --slice 1 --outputdir out model.3mf`.
Between the refresh cases, change only the flat machine `printable_area`.
In each case compare Native and Ares process exit/report `0/0` and
nonempty `out/plate_1.gcode`. Read the effective bed dimensions and tower
settings from the footer and measure the first `cube10.stl` inner-wall
loop center at emitted G-code precision. The tower is disabled in all
three cases.

| Case | Effective bed (mm) | Inner-wall center (mm) | Stored tower anchor (mm) |
| --- | --- | --- | --- |
| Larger refresh: machine rectangle `0x0,280x0,280x230,0x230` | 280 × 230 × 210 | `(140, 115)` | `(30, 230)` |
| Saved pose: `--slice 1 --outputdir out model.3mf` without refresh | 250 × 210 × 210 | `(125, 105)` | `(15, 220)` |
| Equal-size refresh: machine rectangle `0x0,250x0,250x210,0x210` | 250 × 210 × 210 | `(125, 105)` | `(15, 220)` |

Before implementing the port, the larger refresh must fail on pose, not
on preset admission or publication: the base emits the larger bed but
retains the saved XY. The saved and equal-size controls must pass. After
the port, all three must pass in both official and seeded Native modes.
Whole-file G-code equality is not required for the changed-size witness.

## Deferred

Reduced dimensions, height-only changes, simultaneous exclusion changes,
multi-plate origin/stride changes, different printer identity, older-layout
migration, shared-extruder or irregular beds, export-only actions, and
GUI/browser reload behavior are outside this slice.
