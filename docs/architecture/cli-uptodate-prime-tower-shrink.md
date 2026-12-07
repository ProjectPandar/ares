# Rescale a saved prime tower when retained CLI refresh shrinks the bed

Upstream: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Scope

Port the retained-project `shrink_to_new_bed == 2` tower placement behavior from
`OrcaSlicer/src/OrcaSlicer.cpp:4350–4713` for a rectangular, single-plate
CLI `--uptodate` refresh with two configured filaments and
`enable_prime_tower=1`. The refreshed bed is smaller than the saved bed while
height and printer identity remain compatible. The emitted whole normalized
G-code, including the generated prime tower, is the observable contract.

The same-bed `--uptodate` invocation is the control. Larger-bed, equal-size
exclusion, origin-offset, multi-plate, and forced-arrange behaviors are already
covered by adjacent slices and are not changed here.

## Upstream rule

1. Before refresh, retain the saved bed dimensions from the embedded project
   (`OrcaSlicer.cpp:1899–1909`). Resolve the current bed from the refreshed
   configuration (`:4350–4354,4373–4376`). A smaller current width or depth
   selects `shrink_to_new_bed = 2` (`:4414–4443`).
2. For each loaded plate, `check_plate_wipe_tower` starts with the object
   bounds and, when the enabled tower is usable, merges the stored tower
   footprint into that box (`:4539–4580`). The footprint uses the stored
   `wipe_tower_x/y`, estimated tower width/depth, and brim; it is measured in
   the old plate frame before translation. This bounds calculation is the
   input to the shrink-2 center calculation.
3. In `translate_models`, shrink-2 computes the target center from the current
   bed and exclusion span, falls back to the bed midpoint when the combined
   object/tower bounds do not fit the available axis, and translates the plate
   instances by target-center minus the merged old bounds center
   (`:4620–4673`). Apply the resulting XY offset to the tower coordinates
   (`:4683–4691`) and leave Z and tower angle unchanged.
4. When a plate has no corresponding `wipe_tower_x/y` entry, Native reads the
   first entry through `ConfigOptionFloats::get_at` and reuses entry 0
   (`:4648–4649`). Preserve this per-plate entry-0 reuse rather than
   rejecting a short vector. The final plate reset and later tower fit remain
   unchanged (`:4696–4713` and the existing slice path).

## Rust destination

Extend the retained CLI bed-refresh placement boundary in
`crates/ares-core/src/project/domain/profile_input/recenter.rs`, using the
shared saved-bed and tower helpers in
`crates/ares-core/src/project/domain/profile_input.rs`. Keep the existing
`native_cli_slice` admission, preset merge, tower fit, validation, and G-code
emission paths unchanged. The port must update both the loaded project
instances and the raw/typed `wipe_tower_x/y` values consumed by the later fit
and G-code writer.

The short-vector behavior belongs at the tower-coordinate read/update seam:
for each plate, use that plate's entry when present and entry 0 when the
vector is shorter, matching Native's `get_at` behavior. Do not add a new
fallback layer outside this retained refresh boundary.

## Observable checks

Use `tests/parity/validation/skirt_wipe_tower_flush/per-object-tower.3mf`,
which has two `GFL99` filament slots, `enable_prime_tower=1`, and stored tower
coordinates `(150,150)`. The test creates two archive copies differing only
in embedded saved `printable_area`:

- same-bed control: `0x0,220x0,220x220,0x220`;
- shrink witness: `0x0,230x0,230x230,0x230`, refreshed by the current Ender-3
  catalog bed `220x220`.

Both use:

```text
--uptodate --slice 1 --arrange 0 --outputdir out model.3mf
```

Run Native before Ares in both official and seeded lanes. Require exit/report
`0/0`, `plate_index=1`, nonempty G-code, and the prime-tower markers. Compare
whole G-code after normalizing only the generator banner. The unchanged control
must match before the code change; the shrink witness must fail on the base
because Native rescales and recenters the tower while Ares retains `(150,150)`.
After the implementation, both rows must match Native in both lanes.

The test also contains a short-vector regression row with two plates and one
stored tower coordinate pair, verifying that the second plate reuses entry 0.

## Deferred

Height-only changes, bed-origin offsets, larger beds, changed exclusion areas,
multiple independent towers, GUI/browser refresh, explicit preset replacement,
export-only actions, and changes to tower fit or off-bed diagnostics remain
outside this slice.
