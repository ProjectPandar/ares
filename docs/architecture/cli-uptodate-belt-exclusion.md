# Recenter saved belt projects after an equal-size exclusion refresh

This slice follows OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` for a retained CLI `--uptodate`
slice of a saved belt project whose bed size is unchanged but whose
non-empty exclusion area changes.

## Shared bounds and translation

OrcaSlicer records `shrink_to_new_bed = 2` when the old and current bed
sizes are equal but the current non-empty exclusion differs
(`src/OrcaSlicer.cpp:4432–4436`). The shared `check_plate_wipe_tower`
function starts with the plate's object bounds (`:4539–4543`), then the
belt check returns `has_wipe_tower=false` before any tower footprint is
merged (`:4544–4547`). The object bounds are nevertheless retained and
passed to the common `translate_models` lambda (`:4633–4691`). That lambda
centers those object bounds and writes the same plate-local offset to the
stored tower coordinates; belt mode does not get a separate translation
formula.

For the IdeaFormer IR3 V2 witness, the current `250×2000` center is
`(125,1000)` and the object bounds center is `(160,105)`, so Native shifts
by `(-35,+895)`. The stored `(15,220)` anchor becomes `(-20,1115)`. The
new exclusion is the `20×20` rectangle `0x0,20x0,20x20,0x20`; it changes
which exclusion arm is selected but does not alter the belt object-bounds
fallback. Native's `translate_models` mirrors the empty-current-area case at
`OrcaSlicer.cpp:4628–4632`: it initializes `exclude_width` and
`exclude_depth` to `0.f` and replaces them only when
`current_exclude_area.size() >= 4`, using entries `[0]` and `[2]`. Thus five
or more points follow the same first/diagonal rule, while the refreshed
singleton `0x0` is a zero span by the upstream size check, not a special value
check; Ares uses the same four-or-more-points-or-zero rule.

Ares's equal-size single-plate path calls `cli_recenter_bounds` from
`crates/ares-core/src/project/domain/profile_input/recenter.rs:106–110`.
At `crates/ares-core/src/plater/slice_tower_fit.rs:47–48`, the belt currently
returns `None`, so the caller skips the shared translation entirely. Change
only this bounds decision so belt mode returns the existing world object
bounds without adding a tower footprint. Reuse the existing
`translate_plate` and stored-anchor path. Do not add a belt placement path,
change the accepted belt growth/shrink logic, alter tower generation, or
change non-belt tower eligibility.

## Whole-G-code check

Use `tests/parity/belt-placement/ir3-v2-single-part.3mf`, a stock single
filament IdeaFormer IR3 V2 belt project with `belt_printer=1`, current bed
`250×2000`, and stored anchor `(15,220)`. Run same-bed controls with the
saved exclusion `0x0`, and witnesses with the same bed size but saved
exclusion `0x0,20x0,20x20,0x20`. Test saved `enable_prime_tower=1` and `0`.
The command is:

```
--uptodate --slice 1 --arrange 0 --outputdir out model.3mf
```

Run Native first in official and seeded modes. Require successful plate 1
slices, `belt_printer=1`, and no prime-tower toolpaths. Compare whole G-code
with only the generator banner normalized. Same-bed controls match before
the fix. Before the fix, both exclusion witnesses retain `(15,220)` in Ares
while Native emits `(-20,1115)` and moves the object by `(-35,+895)`. After
the fix all four cases match in both modes.
