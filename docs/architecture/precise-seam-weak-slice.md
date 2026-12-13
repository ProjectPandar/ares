# Weak precise seam (Enforced/Blocked/Neutral): source rewrite boundary

Weak half of upstream Precise Seam: helper volumes of type
`PRECISE_SEAM_ENFORCED/BLOCKED/NEUTRAL` do not fix a seam point; they
retype the seam candidates inside the perimeter's intersection zone
with the helper's slice, so the seam placer picks inside or avoids the
zone through its ordinary candidate machinery.

Out of scope (later slices of the same premise): warning aggregation
(`PreciseSeam.cpp:678-693` recording sites,
`SeamPlacer.cpp:2213-2320`, `GCode.cpp:4499-4504`) stays unported;
the sliced-export guard (`project/export/geometry/saved_part.rs:29-35`)
stays until the sliced-export slice. Building on the strong slice and
the seam-paint full-coverage normalization slice: the strong half
(`docs/architecture/precise-seam-strong-slice.md`) already ports
collection for strong volumes, the modifier slice cache, extraction,
insertion and the slicing exclusion; the paint slice ports
`fully_enforced_loop` and the `ignore_full_paint` normalization inside
`paint_candidates`.

## Native source and Rust boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- Types: `src/libslic3r/Model.hpp:363-375` (weak = ENFORCED..NEUTRAL,
  after the strong CENTER..RIGHT range).
- Collection and slicing: `GCode/PreciseSeam.cpp:535-566`
  `init_precise_seam_data` collects weak volumes in model order then
  reverses the list, so application runs lowest priority first and
  the highest-priority (first in the object) weak volume wins by
  last write; `GCode/SeamPlacer.cpp:2138-2147` slices every precise
  volume once per object (strong list, then weak list) into the
  shared cache.
- Strong short-circuit: `GCode/SeamPlacer.cpp:687-710`
  `process_perimeter_polygon` builds one `PreparedPerimeter`, calls
  `insert_strong_seam_point`, and only when it yields no point calls
  `collect_weak_modifier_segments` on the same preparation and the
  still-unmodified polygon.
- Weak collection: `GCode/PreciseSeam.cpp:929-966`
  `collect_weak_modifier_segments` extracts segments per weak volume
  with the same `extract_perimeter_segments` the strong half ports
  (`:408-533`); a fully contained perimeter becomes one
  whole-perimeter segment (`PreciseSeam.hpp:143-154`
  `WeakModifierSegment`), otherwise each extracted segment contributes
  its front/back points and source positions. Type conversion is
  `convert_weak_modifier_type` (`PreciseSeam.cpp:754-778`).
- Weak preparation: `PreciseSeam.cpp:780-927`
  `prepare_weak_modifier_segments` inserts every zone boundary point
  into the candidate polygon (descending source order, vertex snap
  via `insert_point_into_perimeter` `:570-614`, refine helpers via
  `refine_at_vertex` `:618-674` at boundary vertices, scanned
  backwards), computes per-edge zone types with last-write-wins over
  `[left, right)` edge ranges (whole-perimeter zones fill every
  edge), and subdivides enforced edges into steps of at most
  `enforcer_oversampling_distance` (`SeamPlacer.hpp:150`, 0.2 mm)
  with truncating `cast<coord_t>()` points. The boundary insertions
  happen even when no edge is enforced, so zone ends are candidates.
- Candidate generation and paint precedence:
  `SeamPlacer.cpp:750-755` computes
  `ignore_full_paint = intervals.empty() && !inserted_seam_position
  && weak_segments.empty() && fully_enforced_loop(...)`: an inserted
  strong point or any collected weak segment keeps ordinary paint
  typing alive. `ignore_full_paint` suppresses paint-enforced typing
  (`:851-853`) and legacy green oversampling (`:777-782`) for that
  loop only.
- Weak application: `SeamPlacer.cpp:882-886` calls
  `PreciseSeam.cpp:968-1036` `apply_weak_modifiers_to_perimeter`
  after candidates (including paint samples) exist: each zone
  retypes candidates from its left boundary point to its right
  boundary point inclusive, wrapping, in list order (last write
  wins); a whole-perimeter zone retypes every candidate. The
  fully-blocked warning tail (`:1028-1036`) belongs to the deferred
  warnings slice.
- Central enforcer: `SeamPlacer.cpp:888-962` then picks, over the
  final typing, the longest continuous enforced patch (by candidate
  count) and marks its middle candidate — or its middle sharp-angle
  candidate (`sharp_angle_snapping_threshold`,
  `SeamPlacer.hpp:141`, 55 degrees) — as `central_enforcer`. Weak
  zones create no stored seam point and no restore
  (`restore_precise_seam_positions`, `PreciseSeam.cpp:1039-1058`, is
  strong-only); under `spNearest` the retyping steers the pick
  through candidate typing exactly as paint does
  (`SeamPlacer.cpp:2330-2453`).

Constants kept exactly as in the strong slice (integer `coord_t`,
`TOLERANCE_LINEAR = 1000` scaled units, `%` wrap walks), plus
`enforcer_oversampling_distance = 0.2` mm scaled by the coordinate
scale for the enforced-edge subdivision step, and the 55-degree
sharp-angle threshold (`SeamPlacer.hpp:141,150`).

The Rust destination boundary extends the strong slice's module
`project_slice/seam_placement/precise_seam/` with the weak
collection/preparation/application functions, fed by the same
per-object modifier slice cache (generalized to both kinds, weak
list reversed at collection). `seam_candidates::process_polygon`
gains the strong short-circuit order (strong insert, else weak
collect into the polygon before angles/candidates), the
`ignore_full_paint` eligibility terms (`!inserted_seam_position &&
weak_segments.empty()`, `SeamPlacer.cpp:754-755`) passed to
`paint_candidates` as its one added bool parameter — the paint
slice's proof, typing and oversampling logic are otherwise
unchanged — then weak retyping and central-enforcer reselection
over the final candidate slice. Facet-paint candidate generation
itself is not otherwise modified: weak zones are authoritative over
paint typing inside their range because application runs after
paint sampling (`SeamPlacer.cpp:882-886`).

## Included behaviour

1. **Admission.** `capabilities.rs` admits weak and mixed (strong +
   weak) precise volumes on non-belt printers; any precise volume
   on a belt printer stays refused (belt interplay unmeasured, as
   in the strong slice).
2. **Cache.** Per resolved object, weak volumes are sliced at the
   object's layer heights in the centered sliced frame by the same
   recipe as strong volumes, and the weak list is reversed so
   application order is lowest priority first
   (`PreciseSeam.cpp:549-566`).
3. **Collection + preparation** exactly as cited: per-volume
   extraction, whole-perimeter segments, descending boundary
   insertion with vertex snap, backward refine-helper scan,
   last-write-wins edge typing over `[left, right)`, enforced-edge
   subdivision at 0.2 mm steps (only when an enforced edge exists).
4. **Precedence.** Strong hit short-circuits weak collection for
   that perimeter (`SeamPlacer.cpp:696-701`). Full-paint
   normalization is ineligible when a strong point was inserted or
   weak segments were collected (`SeamPlacer.cpp:754-755`); the
   strong case never reaches paint sampling (strong slice), the
   weak case keeps paint typing and green oversampling, then weak
   retyping overwrites zone ranges.
5. **Application + central.** Inclusive wrap-around retyping per
   zone in application order; whole-perimeter zones retype all
   candidates. When weak segments were collected, central-enforcer
   flags from paint sampling are cleared and reselected over the
   final typing by the longest-enforced-patch rule
   (`SeamPlacer.cpp:888-962`, without the exact-paint-interval
   middle refinement; that refinement needs the paint intervals,
   which paint sampling owns — no witness combines exact paint
   ends with weak zones in this slice).

## Deferred / refused in this slice

- Warning aggregation (all `PreciseSeamWarnings` text/masks).
- Belt printers with any precise volume (refused as today).
- Sliced 3MF export guard removal (separate slice).
- Exact-paint-interval middle refinement of the central enforcer
  when weak zones overlap exactly-bounded paint ranges (above).

## Verification

Public-API parity (official + seeded lanes), plain `--slice 1`,
against Native on Native-resaved (`--arrange 0 --export-3mf`)
variants of `saved-precise-seam-volumes/center.3mf` with only the
modifier type changed, plus a mixed variant (strong Center box on
the right wall from z=4 up, weak Blocked box on the front wall up
to z=6, so lower layers are weak-only and upper layers exercise
the short-circuit):

- `enforced.3mf` / `blocked.3mf` / `neutral.3mf` (aligned): seam
  inside, outside, and unaffected-but-boundaried by the zone.
- `enforced-nearest.3mf` / `blocked-nearest.3mf` /
  `neutral-nearest.3mf`: same zones under `nearest`.
- `mixed.3mf` / `mixed-nearest.3mf`: weak-only layers below the
  strong box, strong midpoint seam above it.
- `painted-blocked.3mf`: the all-enforcer cube of
  `saved-seam-painted/seamdiffer.3mf` plus a weak Blocked box over
  its upper +Y wall — full paint is not normalized on weak layers
  (`SeamPlacer.cpp:754-755`), paint typing stands outside the zone
  and the zone retypes to Blocked.
- Cohort: all seam placement / seam paint / precise-seam cases,
  zero pass-to-fail in both lanes; belt+precise shapes remain
  refused.
