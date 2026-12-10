# Force all-plate arrangement after any admitted retained refresh

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) sets `need_arrange` from the explicit arrange option after the saved project refresh, independently of whether bed recentering grew, preserved, or otherwise adjusted the printable geometry (`OrcaSlicer.cpp:4418–4444, 5051–5066, 5343–5347`). With `--slice 0 --uptodate --arrange 1`, the global branch packs unlocked instances and rebuilds plate membership (`:5619–5621, 5688–5727, 6011–6013, 6089–6093`).

Ares must invoke the existing all-plate `arrange_cli_saved_project` branch for a retained `SavedCliBytes` refresh whenever explicit `--arrange 1` is enabled, regardless of the admitted bed outcome. This includes bed growth, verified equal dimensions, printable-height changes, printable-origin changes, and exclusion-area changes. The smaller-bed admission case is outside this slice because Native rejects a saved printable volume larger than the selected stock printer default before arrangement.

`SavedCliBed::recenter` continues to own any translation or shrink/recenter behavior during refresh, but its bed-change classification is not an input to the forced-arrange decision. Remove `CliRefreshBedChange` and its threaded return value if no other consumer remains. Do not add a refusal condition. Existing disabled and omitted arrange behavior, embedded projects, selected-plate routes, export routes, fit-error mapping, wipe-tower handling, and non-refresh arrangement branches remain unchanged.

The focused witness is the fitting two-plate Ender-3 project with the same process and filament settings in official and seeded lanes:

- Changed printable height (`250` to `260`) with `--arrange 1`: Native emits one arranged plate; Ares must match.
- Changed printable origin to an otherwise equal 220 × 220 rectangle offset to `(10,10)`: Native emits one arranged plate; Ares must match.
- Changed `bed_exclude_area` to an empty area with the same printable rectangle: Native emits one arranged plate; Ares must match.

The existing growth, equal-bed, disabled, omitted, embedded, and selected-plate arrangement tests remain regression coverage. Compare status, inventory, complete normalized G-code, and reports in both lanes.
