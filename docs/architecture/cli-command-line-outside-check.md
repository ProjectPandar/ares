# CLI plate-outside check is owned by the plate list

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/` unless noted.

## Upstream boundary

- `PartPlate::check_outside` (`PartPlate.cpp:4524-4625`) chooses one rule from
  its owner: when `m_plater != nullptr` it checks the resolved config regions
  (`:4562-4601`), otherwise it uses the legacy `m_exclude_bounding_box` built
  from `bed_exclude_area` (`:4351,4459`; `PartPlate.cpp:626-643,5159-5161`).
- The CLI constructs `PartPlateList` with `m_plater == nullptr`
  (`OrcaSlicer.cpp:4348`), so every CLI consumer — slicing tower fit,
  single-plate arrange, global arrange, and `--load-assemble-list` arrange —
  gets the legacy rule from the same plate list. No separate CLI outside pass
  is selected by callers.
- `PartPlate::get_extruders` (`:3076-3245`) and
  `PartPlate::estimate_wipe_tower_footprint` (`:3982-4034`) call
  `contain_any_instance_totally` / `contain_instance_totally`
  (`:4494-4521,4852-4890`), which read the outside set produced by
  `check_outside`. A second object touching only a legacy exclusion box's
  convex hull (for example a notched mesh whose missing corner contains the
  box) is therefore outside in the CLI: its filament and height are absent
  from the estimate.

## Ares boundary

- `crates/ares-core/src/plater/plate_list.rs` owns the command-line flag on
  `PlateList`; `outside.rs` branches on it inside `check_outside`'s single
  `outside` path (resolved config regions and IMEX zones for a plater list,
  legacy exclusion boxes only for a command-line list).
- `crates/ares-core/src/plater/plate_list/extruders.rs` and
  `plate_list/wipe_tower.rs` call the single `PlateList` containment and
  extruder queries; there is no `cli` argument or parallel `*_pass` entry.
- CLI sessions mark their plate list command-line-owned at construction:
  global/single-plate arrange (`arrange_job/cli.rs`), assembly-list arrange
  (`arrange_job/cli/assembly_list.rs`), slice tower fit and shrink-2 bounds
  (`slice_tower_fit.rs`). `arrange_job/finalize.rs` rebuilds the arranged
  plate list through the same `PlateList` methods, so its post-arrange
  outside admission also follows the plate list's mode.

## Included behaviour

- The CLI arranger's tower estimate uses the CLI outside result for every
  caller, including single-plate saved-project arrange (`--arrange 1 --slice
  1`) and `--load-assemble-list`.
- Witness A (`bbl-type1-tower/enabled.3mf` rewritten with a 150 mm notched
  second object on filament 2 whose missing corner contains the printer's
  `0..18 x 0..28` legacy exclusion box): native `--arrange 1 --slice 1`
  writes `wipe_tower_y = 211.415` using the 10 mm first-object-only height;
  the old arranger used the resolved-region pass, included the 150 mm object
  and wrote `wipe_tower_y = 205`. Both unlocked and locked plates exercise
  the same selected-plate arrange path.
- Witness B (`--load-assemble-list` with a 10 mm cube on filament 1 and the
  same notched corner object on filament 3, three loaded filaments with
  different prime-volume/adhesiveness settings): native writes
  `wipe_tower_y = 211.415` for the CLI outside result, replacing filament 3
  in the estimate with floor filler 2; the old arranger used the resolved
  pass and kept filament 3 (`wipe_tower_y = 205.915`).
- GUI `PlaterSession` callers keep the resolved-region outside rule.

## Deferred

- No change to arrangement geometry or the slicing tower fit's own CLI
  result; the fit already matched the native legacy result.
- No new outside rule is introduced for locked plates beyond the selected
  plate unlock performed by the CLI current-plate arrange path.

## Failure modes

- A separate `cli` choice on `Towers` or `*_pass` functions lets CLI callers
  silently pass `false` and estimate the tower with resolved regions.
  Single-plate saved-project arrange and `--load-assemble-list` then include
  an object that native's `m_plater == nullptr` check excludes, changing the
  tower position, height-derived depth, or floor-filled filament set.
- Re-checking outside only in the slicing fit leaves the arranger's stored
  tower position wrong before the fit runs; a witness whose final tower is
  re-clamped by the fit can hide the arranger defect, so the tests compare
  the arranged tower position in emitted G-code.
