# Arachne inner-outer-inner first-level order follows libstdc++ `unordered_set` iteration

## Verification basis

The tracked fixture
`tests/parity/wall-generator-arachne/x1c-wall-generator-arachne.3mf`
(Arachne, `wall_loops=2`) with
`--wall-sequence='inner-outer-inner wall'` slices with the
same walls in the same layers in both slicers, but on layer
Z4.0 (the fifth layer; the first layer with the sandwich
reorder active is Z0.4's successor layers) the inset-1 walls
touching the island outer wall print in a different order:
the pinned release prints the four small rectangles at
Y-bands 148, 120, 110, 130 (then the large inner wall), this
code prints 148, 130, 120, 110. The default
`inner wall/outer wall` and `outer wall/inner wall`
sequences on the same fixture, and the classic generator
with `inner-outer-inner wall` on
`tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf`,
are byte-identical in both lanes. Two consecutive pinned
official runs on the fixture differ only in the generator
timestamp line, so a whole-file comparison is stable in
both lanes.

## Upstream producer

- `PerimeterGenerator.cpp:2486-2508`
  `findAllTouchingPerimeters` collects the touching indices
  in `std::unordered_set<int> touchingIndices`, inserts per
  reference in entity order, and returns
  `std::vector<int>(touchingIndices.begin(),
  touchingIndices.end())`: libstdc++ hash-table iteration
  order is observable output.
- `PerimeterGenerator.cpp:2523-2623`
  `reorderPerimetersByProximity` consumes that order
  directly for the first level (`:2528-2547`, expanding the
  outer group through shared first-level lines) and swaps
  the largest first-level perimeter to the end
  (`:2552-2555`). For deeper levels it builds
  `std::unordered_set<int> currentLevelIndices` from the
  previous level vector (`:2573`) and iterates that set as
  the reference stream inside
  `findAllTouchingPerimeters` (`:2574`), then swaps the
  largest current-level perimeter to the front
  (`:2589-2592`).
- `PerimeterGenerator.cpp:2999-3029` gates the
  inner-outer-inner reorder in `process_arachne` on
  `layer_id > 0` and more than two walls, brings
  inset-0 contours to the front (`:3006`), derives the
  thresholds (`:3015-3028`), and calls the proximity
  reorder (`:3028`) before the sandwich scan
  (`:3035-3092`).
- `GCode.cpp:8915-8967` `extrude_perimeters` emits
  `region.perimeters` in collection order; it does not
  resequence walls.

## Ares boundary

- `crates/ares-core/src/project_slice/perimeters/arachne/sandwich.rs:242-266`
  `find_all_touching_perimeters` returns reverse insertion
  order (references reversed, matches collected ascending,
  then the vector reversed). Reverse insertion matches
  libstdc++ iteration only for bucket-collision-free sets.
  On the Z4.0 island the touching set is
  `[1, 12, 13, 14, 15]`; indices 1 and 14 share bucket 1
  (`hash<int>` is the identity, 13 buckets), libstdc++
  iterates `15, 13, 12, 14, 1`, and this code iterates
  `15, 14, 13, 12, 1`.
- `sandwich.rs:102-162` passes the previous level as a
  plain slice in vector order, so the reference stream for
  deeper levels also deviates from the upstream
  `currentLevelIndices` hash iteration (`:2573`).
- The exact libstdc++ `int` hashtable already exists for
  the type1 category depths
  (`project_slice/gcode_emit/wipe_tower/type1/category_depths.rs`):
  GCC14 `functional_hash.h::hash<int>`,
  `hashtable.h::_M_insert_bucket_begin` /
  `_M_rehash_aux(true_type)`,
  `hashtable_c++0x.cc::_Prime_rehash_policy` (prime growth
  from 13, load factor 1, no reserve/erase). This slice
  moves that one emulation to a shared module and uses it
  from both consumers; no second emulation is added.

## Included behavior

- `find_all_touching_perimeters` returns libstdc++
  `unordered_set<int>` iteration order for the touching
  set, modeled with the shared hashtable: references are
  iterated in the caller's stream order, entities are
  probed ascending per reference, and a key's position is
  fixed at its first insertion.
- The deeper-level reference stream is modeled the same
  way: the previous level's indices are inserted into the
  shared hashtable in vector order and iterated in hash
  order, mirroring `PerimeterGenerator.cpp:2573`.
- Single-reference calls (the first level, and every
  `outer_group` expansion step) use the same touched-set
  model with a one-element reference stream.
- The shared hashtable keeps the existing category-depths
  behavior byte-identical (operator[] accumulation, lookup,
  iteration); the move is a pure relocation first, then
  the sandwich wiring in a separate change.

## Deferred behavior

- The `plate` witness
  (`mk4-arachne-ioi-ccw-off-0-plate`) is re-measured after
  this slice as a data point, not a gate. Its earlier
  attribution to outer-group expansion and local touch
  width is not supported by this fixture's ablation (the
  touching sets and grouping agree here); if it still
  diverges after the shared-emulation fix, its remaining
  causes are ranked separately.
- `arachne_lines_touch` (`PerimeterGenerator.cpp:2357-2377`)
  is already ported 1:1 and is not implicated: the touching
  sets are identical, only their order differs.

## Success criteria

- ARA fixture with `--wall-sequence='inner-outer-inner
  wall'` is byte-identical apart from the generator line
  in both lanes (seeded and official).
- ARA control (default sequence) and
  `--wall-sequence='outer wall/inner wall'`, plus the
  classic MK4 `inner-outer-inner wall` and control cases,
  remain byte-identical in both lanes.
- Type1 wipe-tower category ordering is unchanged
  (covered by the existing wipe-tower parity cohort).
