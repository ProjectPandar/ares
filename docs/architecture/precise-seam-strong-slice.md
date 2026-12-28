# Strong precise seam (Center/Left/Right): source rewrite boundary

Premise: precise-seam decomposition for the next CLI slice (strong types
first). This slice ports the strong half
of upstream Precise Seam: helper volumes of type
`PRECISE_SEAM_CENTER/LEFT/RIGHT` fix the external-perimeter seam at a point
derived from the perimeter's intersection with the helper's slice.

Out of scope (later slices of the same premise): weak types
`ENFORCED/BLOCKED/NEUTRAL` (`GCode/PreciseSeam.cpp:754-1036`,
`SeamPlacer.cpp:884`) stay refused; warning aggregation
(`PreciseSeam.cpp:678-693`, `SeamPlacer.cpp:2213-2320`,
`GCode.cpp:4499-4504`) stays unported (discarded-fragment counting is kept
internally by the ported extraction, no user warning is emitted); the
sliced-export guard (`project/export/geometry/saved_part.rs:29-35`) stays
until the sliced-export slice.

## Native source and Rust boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- Types: `src/libslic3r/Model.hpp:363-375` (enum order load-bearing;
  strong = CENTER..RIGHT), `:1032-1039`
  (`is_precise_seam{,_strong,_weak}`).
- Slicing exclusion: `PrintObjectSlice.cpp:169-174`
  (`model_volume_needs_slicing` admits only MODEL_PART/NEGATIVE_VOLUME/
  PARAMETER_MODIFIER) — precise volumes never enter layer regions and their
  (dormant) config never applies as a region override.
- Collection: `GCode/PreciseSeam.cpp:535-566` `init_precise_seam_data`
  (strong volumes in model order; weak reversed — Slice A collects strong
  only and keeps refusing weak at admission).
- Modifier slicing: `SeamPlacer.cpp:2138-2141` slices each strong volume
  once per PrintObject via `PrintObject::slice_single_volume_regions`
  (`PrintObjectSlice.cpp:1798-1810`: the object's existing layer heights,
  in the sliced frame) and caches them with
  `PreciseSeam::prepare_modifier_slices` (`PreciseSeam.cpp:39-47`,
  ExPolygons + per-region bounds, `PreciseSeam.hpp:19-33`).
- Perimeter normalization (`SeamPlacer.cpp:524-533`,
  `extract_perimeter_polygons`): only when precise modifiers are present,
  consecutive duplicate points and the closing repeat are removed from the
  candidate polygon.
- Extraction: `PreciseSeam.cpp:408-533` `extract_perimeter_segments`
  (clip the closed perimeter line against each nearby modifier region with
  `intersection_pl`, bind fragments to source edges, merge intervals into
  segments, full-containment detection), with the binding machinery at
  `:81-365` (`parameter_on_edge`, `interval_on_edge`,
  `append_exact_fragment`, `append_projected_fragment`, `bind_fragment`,
  `snap_cuts_to_adjacent_vertices`, `append_fragment`).
- Strong target: `PreciseSeam.cpp:369-406` `prepare_strong_segment`
  (Center = arc-length midpoint computed in scaled `coord_t` space with
  the `cast<coord_t>()` truncation, Left = segment front point,
  Right = segment back point; segment length measured only for Center or
  when several segments compete).
- Insertion: `PreciseSeam.cpp:570-674`
  (`insert_point_into_perimeter` reuses a vertex within
  `TOLERANCE_SQUARED`, else inserts on the edge, appending on the closing
  edge; `refine_at_vertex` adds helper points `TOLERANCE_LINEAR` from the
  seam vertex, skipping edges shorter than `2*TOLERANCE_LINEAR`).
- Strong selection: `PreciseSeam.cpp:695-752` `insert_strong_seam_point`
  (first strong modifier in priority order with a usable segment wins;
  longest segment, tie → larger y (rear), then smaller x; insertions in
  +1 then -1 refine order).
- Candidate typing: `SeamPlacer.cpp:960-980` — the inserted candidate is
  the single `Enforced` + `central_enforcer`, every other candidate on the
  perimeter is `Blocked`, and `precise_seam_point/index` are stored on the
  perimeter (`SeamPlacer.hpp:65-66`).
- Restore: `SeamPlacer.cpp:2206-2208` (after pick and alignment) →
  `PreciseSeam.cpp:1039-1058` `restore_precise_seam_positions` overwrites
  `final_seam_position`/`seam_index` from the stored precise point.
- Emit: `SeamPlacer.cpp:2330-2453` `place_seam` — finalized perimeters use
  the restored final position; `spNearest` picks among candidates (steered
  by the Enforced/Blocked typing above); the loop is then split at the seam
  point with the usual inner-wall projection.

Constants kept exactly: `PreciseSeam.cpp:74-76`
`MACHINE_PRECISION_SQUARED = 2.5`, `TOLERANCE_LINEAR = 1000` (scaled units;
1 µm at the single 1e6/mm coordinate scale — the literal is scale-independent
upstream; ARD-0130), `TOLERANCE_SQUARED = TOLERANCE_LINEAR^2`.
All segment geometry is integer `coord_t` (Ares `Coord = i64` scaled the
same way); Center midpoint and refine offsets use upstream's truncating
`cast<coord_t>()` on f64 arithmetic (Ares `as Coord` on the f64 result,
toward zero, matching Eigen's cast). No f32 candidate-space shortcuts.

The Rust destination boundary is a new module
`project_slice/seam_placement/precise_seam/` (extraction, insertion,
modifier-slice cache) feeding `project_slice/seam_candidates.rs`
(`process_polygon`, the Ares analogue of upstream's
candidate-polygon-then-candidates sequence at `SeamPlacer.cpp:687-720`)
and consumed by `seam_placement` choices. Existing Ares scaffolding (the
ported SeamPlacer without precise branch) is the compatibility shell; this
slice replaces the refusal in `project_slice/capabilities.rs` for
strong-only objects and adds the slicing exclusion the upstream filter
implies. Facet-paint candidate generation (`seam_placement/paint/`) is
not modified: when a strong precise point is inserted for a perimeter,
paint sampling for that perimeter is skipped because upstream typing
overrides facet paint for it (`SeamPlacer.cpp:965-980` blocks every other
candidate; `:754-755` suppresses full-paint normalization when a precise
point was inserted).

## Included behaviour

1. **Slicing exclusion.** Precise-seam volumes (any of the six types) are
   excluded from the volumes sliced into layer regions, mirroring
   `PrintObjectSlice.cpp:173`; their restored dormant config
   (`project/load/volume_metadata.rs:86-98`) remains export-only. Audit
   points: `raw_intersections::project_volumes` and every other
   `ParameterModifier` consumer on the slice path.
2. **Admission.** `capabilities.rs` admits a project iff no volume is weak
   precise and no precise volume sits on a belt printer (belt interplay is
   unmeasured; refused as today). Strong refusal message key disappears
   for admitted shapes; weak shapes keep `UnsupportedProjectFeature`
   semantics (the staged guard is replaced by the weak slice).
3. **Modifier-slice cache.** Per resolved print object, each strong volume
   is sliced at that object's physical layer slice_z values in the same
   centered sliced frame the perimeter candidates live in (same transform
   recipe as `raw_intersections`: centered object transform, then volume
   transform, XY prescaled by `CoordinateScale::factor()`; Z planes
   unscaled mm), producing per-layer `ExPolygon`s with cached bounds
   (`PreciseSeam.hpp:19-29`). Cache is per resolved object (instances
   share volumes upstream but slicing frames differ).
4. **Extraction + insertion + typing** exactly as cited above, in scaled
   integer coordinates, including: bounds pre-filter, fragments of size
   < 2 dropped, failed-fragment discard counting (result discarded count
   only; no warning channel in this slice), interval merge on
   `(edge, begin<=end or first==last)`, segment tail/head join at vertex
   zero, full-containment (exact + sub-micron gap rule) ⇒ modifier skipped
   for that perimeter, longest-segment/tie-break, vertex-snap insertion,
   ±refine insertion order.
5. **Candidate integration.** `SeamPerimeter` gains the precise point/index
   (upstream `SeamPlacer.hpp:65-66,124`); the inserted point and its refine
   neighbours are polygon vertices before angle computation, so candidate
   angles match upstream's modified-polygon computation
   (`SeamPlacer.cpp:710-725`). The precise candidate is
   `Enforced + central_enforcer`; all other candidates of that perimeter
   are `Blocked`. `spNearest` steering comes from this typing through the
   existing nearest runtime (no stored final position is consumed there,
   upstream `SeamPlacer.cpp:2386-2397`).
6. **Restore.** After alignment/random choices are made, perimeters with a
   precise point have their choice overwritten (seam index + final
   position), mirroring `restore_precise_seam_positions`. Layers without a
   precise segment keep their ordinary choice (measured Native behaviour:
   `center.3mf` below the modifier keeps the aligned seam; `dormant.3mf`
   below-modifier seam moves only through the ordinary alignment inputs,
   which now include the precise candidates on affected layers).

## Deferred / refused in this slice

- Weak precise volumes (any weak volume on an object ⇒ still refused).
- Belt printers with any precise volume (refused as today).
- Warnings (failed/multiple/full-containment/no-effect user text).
- Sliced 3MF export guard removal (separate slice).
- Facet-paint full-coverage normalization interplay beyond § above
  (owned by the seam-paint slice; `paint/` untouched here).

## Verification

Public-API parity (official + seeded lanes), plain `--slice 1`:

- `saved-precise-seam-volumes/center.3mf` — Center midpoint seam on
  intersecting layers only.
- `saved-precise-seam-volumes/dormant.3mf` — Left segment-front seam on
  intersecting layers only; dormant `wall_loops=3` config provably inert.
- New Right fixture (same geometry, `precise_seam_right`, Native-resaved
  like the existing invalid/onnormal export fixtures) — segment-back seam.
- Cohort: all seam placement / saved-seam / precise-seam cases, zero
  pass→fail in both lanes; weak-precise and belt+precise shapes remain in
  the existing refusal expectations (no test may assert Ares refuses what
  Native accepts *within this slice's admitted reach* — weak/belt are
  outside it by design).
