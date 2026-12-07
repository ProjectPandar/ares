# Recenter saved belt projects when CLI refresh grows the bed

This slice follows OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` for a retained CLI `--uptodate`
slice of a saved belt project onto a larger rectangular, zero-origin bed.

## Shared growth decision

`src/OrcaSlicer.cpp:4414–4424` selects `shrink_to_new_bed = 1` when the
saved printable width or depth is smaller than the refreshed bed. The same
`translate_models` lambda at `:4633–4652` computes the center delta for all
printer types; it does not have a belt-specific placement formula. The
stored tower anchor receives the same plate-local delta at `:4683–4691`.

For the IdeaFormer IR3 V2 fixture, the saved bed is `230×2000` and the
catalog bed is `250×2000`. The object bounds center is `(160,105)`, but
shrink-to-new-bed mode 1 centers the saved and current plate grids: the
saved center is `(115,1000)` and the current center is `(125,1000)`.
Therefore Native translates the object by `(+10,0)` and the stored anchor
`(15,220)` by the same local delta to `(25,220)`. Infinite belt Y does not
change this calculation; the unchanged depth contributes zero.

The accepted retained belt-shrink fix already puts `belt_printer` first in
the shared tower-footprint decision. Keep that ordering and reuse the
existing `translate_to_larger_bed` helper for belt growth. Remove only the
belt-specific early return that currently prevents the common growth
translation. Do not add a belt placement path, change belt-frame transforms,
modify shrink-2 behavior, or alter non-belt larger-bed and equal-size
exclusion arms.

## Whole-G-code check

Use `tests/parity/belt-placement/ir3-v2-single-part.3mf`, a stock single
filament IdeaFormer IR3 V2 belt project with stored anchor `(15,220)`.
Generate saved-bed variants `250×2000` (same-bed control) and `230×2000`
(growth witness), both with saved `enable_prime_tower=1` and `0`.
Both resolve to the current catalog bed `250×2000`.

```
--uptodate --slice 1 --arrange 0 --outputdir out model.3mf
```

Run Native first in official and seeded modes. Require successful plate 1
slices, `belt_printer=1`, and no prime-tower toolpaths. Compare whole G-code
with only the generator banner normalized. The same-bed controls and the
already-fixed shrink controls match on the base. Before this fix the two
new growth witnesses retain `(15,220)` in Ares while Native emits `(25,220)`
and moves the object by `(+10,0)`. After the fix all six belt cases match in
both modes.
