# Recenter saved belt projects on a smaller bed

This slice follows OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` for a retained CLI `--uptodate`
slice of a saved belt project onto a smaller rectangular, zero-origin bed.

## Tower eligibility and placement

`src/OrcaSlicer.cpp:4414–4424` selects `shrink_to_new_bed = 2` when the
current bed is smaller. `check_plate_wipe_tower` measures the plate's
object bounds first (`:4540–4543`). It then checks the belt flag before
checking the coordinates, printable instances, sequence, or filament
count. A belt gets no tower footprint (`:4544–4547`), regardless of the
saved tower flag. This does not suppress object placement or change the
stored anchors' participation in the later writeback.

`translate_models` uses the same shrink-2 calculation for the belt
(`:4654–4681`). On the IdeaFormer IR3 V2 fixture the old instance bounds
in XY are `(155,100)` to `(165,110)`, with center `(160,105)`. The current
bed is `250×2000` mm with no exclusion span or shared-center override.
Plate 1's origin is zero before and after refresh. Native evaluates the
center of the full rectangular bed as `(250/2, 2000/2) = (125,1000)` and
subtracts the object center, yielding `(-35,+895)` mm. In particular,
`+895` comes from `1000 - 105`: the shrink arm recenters both axes even
though only the width was reduced and the printer has an infinite-Y belt.
The stored anchor receives the same XY shift on plate 1 (`:4683–4691`),
from `(15,220)` to `(-20,1115)`. Neither the instance Z nor the tower angle
is changed by recentering.

In Ares, admit supported belt projects to the existing shrink-2 path in
`crates/ares-core/src/project/domain/profile_input/recenter.rs`. Put the
belt rejection of the tower footprint first in the ordered plate checks in
`crates/ares-core/src/plater/slice_tower_fit.rs`. Reuse the object bounds,
world/grid translation, and stored-anchor writeback shared with non-belt
projects. Do not change larger-bed or equal-size exclusion placement, belt
support admission, belt-frame transforms, or tower generation.

## Whole-G-code check

Use `tests/parity/belt-placement/ir3-v2-single-part.3mf`, a single-filament
stock belt project with support off and stored anchor `(15,220)`. The
same-bed controls save `250×2000`; the shrink witnesses save `270×2000`.
Both resolve the `250×2000` catalog bed. Run both bed cases with the saved
`enable_prime_tower` set to `1` and to `0`, keeping the anchors present.

```
--uptodate --slice 1 --arrange 0 --outputdir out model.3mf
```

Run Native first in official and seeded modes. Require a successful slice
of plate 1, an emitted belt configuration, and no prime-tower toolpaths.
Compare whole G-code with generator-banner normalization only. The same-bed
controls match on the base; both shrink witnesses differ because the base
leaves the saved placement and anchors unchanged. After the fix all four
comparisons match Native in both modes.
