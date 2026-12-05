# SPEC: Pragostroj tree(auto) hole propagation

## Status

GO specification. This is a source-cited rewrite slice; it does not add a new
Ares-owned support pipeline.

## 1. Premise and boundary

The Pragostroj `tree(auto)` / `tree_slim` feature-plate witness first differs
in the descending hole-propagation stage. Contact-node generation, node drop,
node smoothing, raw base areas, and grouped base areas match Native before this
stage. Native adds two holes from support layer 1 to layer 0; Ares adds neither.
The missing holes produce three Native sheath rings versus one Ares ring, then
three versus one outline and different extrusion-entity groups. The later
travel and retract difference is downstream.

The upstream owner is the `!with_infill` branch of
`OrcaSlicer/src/libslic3r/Support/TreeSupport.cpp:2711-2795`, called from
`TreeSupport::generate_toolpaths()` at `:1532`. Its relevant operations are:

- `intersects_contour` at `:2715-2737`;
- descending support-layer traversal and `holePropagationInfos` at
  `:2739-2769`;
- new-hole translation and offset at `:2770-2782`;
- continuation lookup, translation, offset, and state update at
  `:2783-2795`.

The Rust destination is
`crates/ares-core/src/project_slice/support_material/tree/non_organic/drawing/hole_propagation.rs:22-126`,
called by `drawing.rs:131-141` (the propagation call is inside the
`lightning.is_none() && !with_infill` path). The contour helper destination is
`drawing/contour_intersection.rs:14-57`. Existing drawing and toolpath modules
remain compatibility shells around the named `TreeSupport` concepts; this
slice does not create another support-generation abstraction.

The pinned upstream reference is OrcaSlicer
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. The paired producer traces are
kept outside the repository and are not committed.

## 2. Exact behavior included

### 2.1 Contour intersection

Port the upstream helper's observable semantics, not merely its name:

1. Call `intersection_pl` on the ExPolygon boundary polylines and the
   candidate hole ExPolygon. An empty result means the contours do not
   intersect and the helper returns false.
2. For every vertex `from` of the candidate hole, visit every contour of the
   lower ExPolygon (outer contour and holes) and obtain that contour's
   `closest_point(from)`.
3. Track the minimum and maximum `vsize2_with_unscale` distance and the
   associated hole/area/farthest points exactly as the upstream loop does.
4. Return true immediately when a distance is below `dist_thresh` (`0.01`).
   Do not finish the loop or replace this early return with a later aggregate
   predicate.

The Rust helper may use its existing geometry API, but its boundary
intersection, closest-point loop, scaled-distance threshold, and early-return
behavior must remain equivalent to
`TreeSupport.cpp:2715-2737`. The first differing witness is not evidence for
changing this helper independently.

### 2.2 First branch: the witness branch

The accepted producer trace records `PROP_ADD 1 0 new 0` and
`PROP_ADD 1 0 new 1`. Therefore both witness additions take this first
upstream branch:

```text
base_area_lower.contour.contains(hole.points.front())
    && !intersects_contour(hole, base_area_lower, ...)
```

Port this branch exactly:

1. Select a lower base area whose contour contains the first point of the
   current hole and for which `intersects_contour` is false.
2. Copy the hole and translate it by
   `normal(pt_on_expoly - pt_on_poly, line_width_scaled / 2)`.
3. Offset the translated polygon by `-line_width_scaled / 4` using `jtSquare`.
   The negative offset is the upstream expansion of the new hole.
4. If the offset produces a polygon, append its first result to the lower
   area's holes and record propagation state with depth `25`, the translation
   direction, and `pt_far_on_poly`.
5. Preserve the upstream break after the matching lower area-group attempt.

The public parity fixture must observe the complete G-code stream, including
these resulting inner outlines. It must not assert a private helper call
count or a trace-file format.

### 2.3 Second branch: safe continuation definition

The upstream continuation branch is:

```text
holePropagationInfos.find(&hole) != end
    && depth > 0
    && base_area_lower.contour.contains(farPoint)
```

It copies and translates the hole by the stored direction, offsets by
`+line_width_scaled / 2` with `jtSquare`, advances `farPoint` by
`direction * 2`, decrements depth, appends the first offset result, and records
state for the appended hole.

Do not port the upstream pointer-keyed map literally. Native keys
`holePropagationInfos` by `&base_area_lower.holes.back()`, but the subsequent
`holes.push_back()` can reallocate the vector and invalidate that pointer.
A later lookup can therefore depend on allocator behavior and invoke stale
address undefined behavior. This is an upstream-UB exclusion under the
no-UB-port rule.

The Rust definition must carry the same continuation values by a stable logical
hole identity, not by an address into a growable hole vector. The existing
logical identity shape `(layer, area kind, area index, hole index)` is suitable:
when a new hole is appended, register its `PropagationInfo` under that stable
identity and use the identity while descending. Preserve the upstream depth,
direction, far-point containment test, `+line_width_scaled / 2` `jtSquare`
offset, `direction * 2` advance, and decrement semantics. Never retain a raw
reference or pointer to an element that may be invalidated by `push_back`.

**Avoid-UB fixture note:** the accepted Pragostroj fixture exercises only the
first branch. Do not add a regression fixture whose expected result depends on
the Native continuation lookup after a potentially reallocating
`push_back`; that would codify allocator-dependent UB. Continuation coverage
requires a separately proven no-reallocation upstream fixture or an upstream
safe-key correction before it can be used as parity evidence.

### 2.4 Outer-group condition is intentional

Inside the upstream lower-area loop, the condition is literally:

```text
if (area_group.type != SupportLayer::BaseType) continue;
```

It tests the outer/current `area_group`, not `area_group_lower`. Port this
behavior faithfully. Do not silently correct it to test the lower group. The
outer loop has already selected a base current group, so this is deterministic
upstream behavior, even though the condition is easy to misread.

## 3. Included and deferred behavior

Included:

- `TreeSupport::generate_toolpaths`'s non-infill/tree-slim hole propagation
  boundary described above;
- the exact `intersects_contour` semantics;
- the first-branch geometry and its `-line_width_scaled / 4`, `jtSquare`
  offset;
- safe, value-preserving continuation state with the upstream
  `+line_width_scaled / 2`, `jtSquare` offset, without stale addresses;
- the upstream outer-group condition;
- the Pragostroj feature-plate witness with strict complete-stream parity in
  official and seeded lanes after implementation.

Deferred:

- the adjacent `with_infill` and global-lightning branches;
- roof-1st-layer expansion and other code following the hole loop;
- other support styles, support profiles, materials, nozzle variants, belt or
  raft cases, and painted support;
- generic Clipper changes, retraction/z-hop changes, and downstream sheath or
  entity-dispatch changes unless the corrected propagation output proves a
  separate upstream divergence;
- any fixture that relies on the unsafe Native pointer-key continuation.

## 4. Verification plan and exit criteria

Before changing production code, add the public parity case in the existing
stock-preset parity structure using the feature plate and the Pragostroj
machine/process/filament presets. The case must run in official and seeded
modes and compare complete Native/Ares G-code, without committed Native
artifacts or private implementation assertions.

The implementation slice exits only when:

1. The witness reaches the same propagated layer-0 holes and downstream
   first-layer outline entries as Native.
2. Complete G-code is byte-identical modulo the existing generator timestamp
   normalization in both lanes.
3. Existing support parity cases remain green.
4. `cargo fmt --check`, workspace Clippy with warnings denied, the relevant
   nextest parity suite, and the required WASM check pass.
5. The continuation state has no raw address dependency and the regression
   fixture does not rely on allocator-dependent behavior.

No production code or test is part of this specification commit.
