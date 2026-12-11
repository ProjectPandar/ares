# Top-surface Concentric forced fill orders (inward/outward)

Gate: the unchanged tracked control
`option_coverage::wall_generator_arachne::wall_generator_arachne_matches_complete_output`
passes the strict-byte harness in the seeded lane at base; the
the official nextest profile excludes this seeded-only fixture by
design, `.config/nextest.toml` parity-official filter). Seeded-only
RED/GREEN for this fixture is therefore the established convention
(same gate as the tracked control): the fixture's uninitialized
`; printing object` IDs make official double replay differ, so
both-lane evidence for this spec means seeded-lane strict bytes
plus official-lane profile exclusion (0 tests run by design). The
earlier canonical-stream raw-CLI measurements are therefore
superseded by harness measurements with this same seeded oracle;
this spec and its tests use the harness comparison
(`NativeCase::compare`, strict ordered bytes after the
generated-by line), not the canonical comparator.

## Upstream producer (OrcaSlicer v2.5.0, 40ecc66f78)

- `src/libslic3r/Fill/Fill.cpp:1010-1014`: for `ipConcentric` on
  `erTopSolidInfill`, `params.fill_order` takes
  `region_config.top_surface_fill_order.value`.
- `src/libslic3r/Fill/FillConcentric.cpp:146-154` collects every
  Arachne extrusion line loop-major (`for loop : loops`, push each
  `ExtrusionLine`); `:156-165` stable-sorts by `inset_idx`
  (ascending inward, descending outward) only when forced;
  `:167-176` rotates closed loops to the junction nearest the
  previous end, `last_pos` seeded at `Point(0,0)` per
  `_fill_surface_single` call; `:178-190` `clip_end` + validity
  filter; `:193-194` `reorder_by_shortest_traverse` only when not
  forced.
- `src/libslic3r/Fill/FillBase.cpp:195,200-205`: the fill
  collection is `no_sort` when the order is forced
  (`keep_fill_order`), so its children keep their sorted order.
- `src/libslic3r/GCode.cpp:8989,8999`: the writer still chains the
  region's infill entities (collections included) with
  `chain_and_reorder_extrusion_entities(extrusions,
  m_last_pos.to_point(), reversed)`, then chains a collection's
  children only if `!no_sort`.
- `src/libslic3r/ShortestPath.cpp:1429-1462`
  (`chain_extrusion_entities_impl`, improve=true overload):
  greedy constrained chaining, then exact chaining for <=8
  entities or `improve_chain_by_local_search` plus a nearest-next
  candidate comparison otherwise. Loop endpoints collapse
  (`ExtrusionLoop::last_point == first_point`,
  `is_loop()` forces `can_reverse` handling); collection reversals
  respect `can_reverse() == !no_sort || is_reverse`
  (`ExtrusionEntityCollection.hpp:86-91`).

## Ares boundary

- `group_fills/params/projection.rs:97-108`: `fill_order` from
  `top_surface_fill_order` for `TopSolidInfill`.
- `fill_entities/concentric/generate.rs:115-125`: Arachne lines are
  flattened bucket-major (`toolpaths.into_iter().flatten()`) and
  stable-sorted by `inset_index` when forced — equal-inset source
  order can therefore differ from upstream's loop-major collection
  before the sort.
- `fill_entities/concentric.rs:161-180`: forced order finalizes
  per generation domain
  (`finalize_standard_polylines(walls, loop_clipping, true)` with
  origin-seeded rotation per domain); `:196` forced paths get
  `can_reverse = false`; collections pushed `no_sort: true`
  (`:212-215`).
- `fill_entities/concentric/finalize.rs:10-40`: rotation, clip,
  filter.
- `gcode_emit/motion/layer.rs:215-235` (`emit_infills`):
  top-level `chain_and_reorder_entities_const(entities,
  local_cursor)` chains collections as units; children chained
  only when `!collection.no_sort`.
- `perimeters/classic/shortest_path/entity_chain.rs:30-110`:
  chain + improve mirror (`improve.rs`: exact for <=8, else local
  search + nearest-next). Collection `can_reverse() == !no_sort`
  (`entity_chain.rs:151-153`).

## Witness (harness, this spec's tests)

Tracked fixture
`tests/parity/wall-generator-arachne/x1c-wall-generator-arachne.3mf`
(SHA-256 `c93f999d...bcc98`), one/two saved GUI values changed:
`top_surface_pattern` `monotonicline -> concentric`
(`Tab.cpp:3167`) and `top_surface_fill_order -> inward|outward`
(`Tab.cpp:3168`). Seeded lane (official profile excludes this
fixture family; tests early-return via
`seeded_reference_enabled()` exactly like the tracked control).

Pre-fix (raw CLI canonical measurements that motivated this spec,
identical in both lanes): first large divergence at Z8.2 — Native
prints Sparse infill before Top surface, Ares prints Top surface
first; 23 (inward) / 25 (outward) large canonical regions through
Z8.6; net extrusion equal (103.690), positive-ΔE sums differ
(39.6/37.9). The accepted default-order binary `c2834d8b14` leaves
both forced cases unchanged while bringing default-order and
internal-solid cases to zero large regions, so the forced root is
separate from the per-domain-reorder root.

## Confirmed mechanism (Native gdb instrumentation, 2026-12-11)

Instrumenting the seeded Native binary (DWARF via separate
debug file, breakpoints on `Fill::connect_infill` main impl and
`chain_and_reorder_extrusion_entities` const overload; logs in
gdb instrumentation logs retained with the slice evidence):

- At the Z8.2 island writer call (start cursor
  `(-27437459,-13723331)` scaled, matching Ares's dump frame),
  Native has **4 entities and all four are
  `ExtrusionEntityCollection`** — including the sparse
  InternalInfill entity. Ares instead flattens its sparse
  crosshatch collection into a single reversible `Fill` path
  entity (dump: `FillPath role=InternalInfill npts=52`).
- Why: upstream `group_fills` (`Fill.cpp:909-915`) declares one
  `SurfaceFillParams params;` before the region/surface loop and
  reuses it for every surface. `fill_order` is assigned only at
  `Fill.cpp:1010-1014` for center-based patterns
  (`ipConcentric|ipSpiralInset|ipArchimedeanChords|ipOctagramSpiral`)
  on top/bottom roles — it is **never reset** for other surfaces.
  A forced top-surface order therefore leaks into every
  subsequent surface of the same layer (surfaces before the first
  forced center-based top/bottom surface keep `Default`).
  `Fill.cpp:1450` copies the leaked value into `FillParams`, so
  `FillBase.cpp:200-205` sets `eec->no_sort = true`
  (`keep_fill_order`) and `:221-223` calls `set_reverse()` on
  the surface's entities. `Region::append`
  (`GCode.cpp:11745+`) then keeps the sparse collection as one
  `no_sort` unit (`can_sort()==false`,
  `ExtrusionEntityCollection.hpp:85-91`), so the writer chain
  treats it as a non-reversible collection — exactly the
  reversibility condition under which Native's emission order
  `[Internal, Sparse, Top, Internal]` is the exact-DP optimum
  (brute-force verified against Ares endpoint dump; see below).
- Ares diverged because `group_fills/params/projection.rs`
  explicitly reset `fill_order` to `Default` for every
  non-center-based surface (and its guard listed only
  Concentric|SpiralInset), so leaked surfaces stayed sortable
  and reversible in Ares.
- Port (exact upstream behaviour): thread the leaked
  `fill_order` state in Ares projection (update only on
  center-based top/bottom surfaces, reset per layer mirroring
  the per-`group_fills` construction, guard extended to
  ArchimedeanChords|OctagramSpiral per `Fill.cpp:1010`), keep
  batching on the full params compare (already includes
  `fill_order`, `coalesce.rs:150`, mirroring upstream
  `SurfaceFillParams` set ordering), and enforce
  `FillBase.cpp:200-205` centrally in `fill_entities/generate.rs`
  (collections created for a surface with
  `fill_order != Default` become `no_sort`). Children
  `set_reverse()` (`FillBase.cpp:221-223`) has no observable
  effect once the collection is a `no_sort` unit (children are
  not chained, `GCode.cpp:8999` / `layer.rs emit_infills`), so
  it is not ported separately; gap-fill entities are appended
  after that call upstream (`FillBase.cpp:227`) and likewise
  stay unchained inside `no_sort` units here.

Experiments disproven before this confirmation (kept in spec
history): global/scoped Oriented crosshatch paths break
Z0.8/Z1.2 and the tracked control; disabling Ares
`connect_infill` or append-stage `join_close_ends` does not
change Z8.2 order. `connect_infill` join-count differences are
therefore not the root for this witness: upstream and Ares both
emit one sparse path for the expolygon; the difference is
solely the leaked `no_sort` flag (Native gdb: sparse entity is
an `ExtrusionEntityCollection`).

## Mechanism isolation (measurements)

Gate first: the unmutated tracked control
passes the strict-byte harness in the seeded lane at base
(`gate-seeded.log`; official profile excludes this seeded-only
fixture by design). The raw-CLI canonical witness above is
therefore superseded: my sweep used `--slice 1 --outputdir`
while the harness uses `NativeCase` API+CLI (`slice -o out`,
deterministic metadata) — different argv/env. The failing-first
harness tests in `runner/concentric_top_forced_order.rs` are RED
in the seeded lane at base (`failingfirst-seeded.log`: both
forced cases fail strict-byte compare, first difference in the
header time line, expected 7243687/7241371 bytes vs actual
7239433/7237606).

Isolated so far (temporary env-gated dumps in `entity_chain.rs`
and `gcode_emit/motion/layer.rs`, since removed; logs in the
evidence dir):

- The divergence is at writer-level chaining in `emit_infills`,
  not inside the Top-surface segment: the Z8.2 Top segment is
  internally byte-identical between engines (same first/last
  E-lines, same travel target X122.416 Y102.325 inward /
  X120.014 Y101.773 outward in both engines). Dump of the island
  call at Z8.2 (object-local scaled coords): entities
  `[0]=InternalCollA(rev=F), [1]=InternalCollB(rev=F),
  [2]=Sparse FillPath InternalInfill 52pts(rev=T),
  [3]=TopColl(rev=F)`; Ares greedy and final chain are both
  `[0,3,1,2rev]` (exact DP, n=4). Native emits `[0,2,3,1]` all
  forward. Brute force over the same endpoints/start: with
  ent2 reversible the optimum is Ares's `[0,3,1,2rev]`
  (19.75mm); with ent2 non-reversible the optimum is exactly
  Native's `[0,2,3,1]` (34.15mm). No start position makes the
  reversible optimum match Native.
- Hypotheses 2 and 3 above are ruled out as the *sole* cause:
  the Top segment's internal order and endpoints already match
  Native in both forced cases (only its position in the island
  emission differs), so neither flatten order nor per-domain
  rotation seeding diverges observably here.
- Reversibility experiments disproven as global fixes (both
  break previously-passing output):
  (a) all crosshatch paths -> `Oriented` (discarded experiment):
  breaks early layers (Z0.8/Z1.2 canonical regions, control
  class output changes);
  (b) scoped: only single-path crosshatch collections whose
  `connect_infill` joined >1 pre-connect polylines -> `Oriented`
  (discarded experiments): same Z1.2-class breakage and the
  tracked arachne control itself FAILS strict-byte. So upstream
  sparse paths are reversible in general; ent2's non-reversibility
  in Native's chain, if real, must arise from a mechanism that
  does not apply (a)/(b)-style globally — none found in
  `FillParams.can_reverse` (only `ipGrid` assignment,
  `Fill.cpp:1479`), `FillBase.cpp:221-223` set_reverse
  conditions, or `ExtrusionPathOriented` creation (only via
  `extrusion_entities_append_paths(can_reverse=false)`, never
  passed at the sparse call site `FillBase.cpp:216`).
- Remaining hypotheses, ranked:
  1. Upstream island entity list differs: Ares crosshatch for
     ent2's expolygon goes pre-connect 7 -> post-connect 1
     (`fill/cross_hatch.rs` dump: `pre_connect_n=7 post_n=1`),
     then append-stage `join_close_ends` is a no-op. If upstream
     `connect_infill` (`FillBase.cpp:1731+`) leaves >1 paths for
     the same 7 lines, the upstream island has n>4 entities and
     takes the greedy+improve path (`ShortestPath.cpp:1429-1462`)
     instead of exact DP — which can produce Native's
     non-optimal order. Ares `connect/apply.rs` + `order.rs`
     (arc sort + count_joins simulation choosing the order that
     maximizes joins) is the prime suspect for over-joining
     vs upstream; the two `count_joins` simulations differ
     subtly in second-pass `consumed` marking
     (`FillBase.cpp:1866-1913` vs `connect/order.rs:62-110`).
     Disabling Ares `connect_infill` or append-stage
     `join_close_ends` experimentally does NOT fix Z8.2
     (discarded experiments: same first divergence), so a
     correct fix must match upstream's join decisions, not
     merely avoid joining.
  2. Upstream island grouping includes extra entities (e.g.
     gap-fill children appended by `_create_gap_fill`,
     `FillBase.cpp:341+`, density>=1 gated — sparse density is
     15% here so unlikely) changing n and the chain path.
  3. Ares `chain_segments_exact` tie-breaking vs upstream
     (`geometry/chain_points/exact.rs` mirrors
     `ShortestPath.cpp:104-137` closely; costs here are not
     tied, so this cannot explain Z8.2 by itself).

Resolved by the Native gdb dump above (ent2 is a
`no_sort` collection unit in Native): hypotheses 1–3 are
superseded by the confirmed `fill_order` leak mechanism.
The fix ports that leak (projection state threading + central
`no_sort` enforcement in `fill_entities/generate.rs`); both
forced tests and the tracked control are GREEN seeded with it
(seeded-lane harness run). RR cohort vs pristine base pending at
spec time; see evidence dir `rr-*.log`.

## Deferred

Internal-solid Concentric (covered by the accepted default-order slice),
bottom forced orders (accepted top/bottom forced-order slice),
concentric-ironing arc
centre, spiral-inset/archimedean/octagram forced projections.
