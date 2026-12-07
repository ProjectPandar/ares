# Recenter saved by-object plates on a smaller bed

This slice follows OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` for a retained CLI `--uptodate`
slice of a saved project onto a smaller rectangular, zero-origin bed.

## Plate bounds and translation

`check_plate_wipe_tower` in `src/OrcaSlicer.cpp:4539–4597` starts with the
bounds of the plate's objects. After the belt and coordinate checks, it
omits the tower footprint in this order:

1. The plate has no printable instances (`:4550–4555`).
2. The effective print sequence is by object and the plate has more than one
   printable instance (`:4557–4563`). The plate's sequence takes precedence
   over the global sequence (`:4525–4538`).
3. The plate uses at most one filament and smooth timelapse is inactive
   (`:4565–4571`).

`translate_models` consumes those bounds in the shrink-2 arm
(`:4654–4681`). It centers the available bounds even when they contain only
objects. The stored tower coordinates receive the plate-local XY shift when
present (`:4683–4691`).

In Ares, keep the ordered checks in the shared bounds pass in
`crates/ares-core/src/plater/slice_tower_fit.rs`. Use the existing object
bounds when a plate's tower footprint is omitted, and apply the existing
shrink-2 placement and stored-anchor writeback in
`crates/ares-core/src/project/domain/profile_input/recenter.rs`.

The measured case covers by-object suppression with a stored anchor pair.
Resolution of absent coordinates, belt setups, and changes to the
larger-bed and equal-size exclusion arms are outside this slice.

## Whole-G-code check

Use `tests/parity/validation/skirt_wipe_tower_flush/per-object-tower.3mf`.
It saves two `GFL99` slots, `enable_prime_tower=1`, and the anchor
`(150,150)`. Set plate 1 to `by object` and place its two objects at
`(90,160)` and `(90,68)` so the sequential slice fits. Save a `220×220` bed
for the control and a `230×230` bed for the witness. Both resolve to the
same `220×220` Ender-3 catalog bed. Run the following command:

```
--uptodate --slice 1 --arrange 0 --outputdir out model.3mf
```

Run Native first in official and seeded modes. Require a successful slice
of plate 1 with no generated prime tower. Compare the whole G-code with
generator-banner normalization. The same-bed control matches before the
fix. For the shrink case Native moves the objects by `(20,-4)` and the
saved anchor to `(170,146)`. The base retains both the old object positions
and the old anchor. After the fix the complete output matches in both
modes.
