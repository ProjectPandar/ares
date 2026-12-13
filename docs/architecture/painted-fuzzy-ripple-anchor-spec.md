# Spec: classic Ripple anchor arithmetic uses raw doubles

Status: proposed; this spec precedes the public tests and the fix.
Upstream boundary: `OrcaSlicer/src/libslic3r/Feature/FuzzySkin/FuzzySkin.cpp`
`ripple_phase_shift_rad`, `ripple_anchor_arc_mm`, `fuzzy_polyline_ripple`
(pinned upstream `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), consumed through
`apply_fuzzy_skin` (classic masked apply, segment split/rotation) and
`fuzzy_polyline`. Ares destination:
`crates/ares-core/src/perimeters/fuzzy_skin_noise.rs` (Ripple sampling),
dispatched from `crates/ares-core/src/perimeters/fuzzy_skin.rs`
(`fuzzified_scaled_points`) and applied by
`crates/ares-core/src/project_slice/perimeters/classic/fuzzy_skin.rs`
(whole-polygon and per-segment masked apply). Existing Ares scaffolding in
these files is a temporary compatibility shell around the cited upstream
functions; this slice replaces its quantization deviation (below) with the
upstream arithmetic. Included behaviour: classic-polygon Ripple anchor and
closest-point computation on raw doubles. Deferred: Arachne Ripple (already
raw, separate implementation), seeded/coherent noise sample points (outside
the classic Ripple path; their inputs are `unscale_` of integer sample
bases, see audit row 8), and every structural admission clause.

## Problem

Upstream anchor arithmetic works on raw `double` millimetre values:
`unscale_` of `coord_t` points, the Y=0 crossing interpolation, and the
closest-point projection are never quantized. Ares routes the converted
points, the anchor crossing, and every projection through
`Point2::new` (`crates/ares-core/src/segments.rs`), which rounds each
coordinate to a 1e-6mm grid (`round_6`). For a degenerate out-and-back
per-wall Ripple segment (a straight wall traversed forward and back along
the wrap edge), the two Y=0 crossings (forward edge and wrap edge) can
then collapse onto the same grid point: the leftmost-crossing comparison
and the closest-arc distance comparison both become manufactured ties,
and the first edge wins where upstream's strictly smaller wrap crossing
wins. The anchor arc then jumps by almost the whole segment perimeter
and the Ripple phase on that wall is wrong for that layer, silently
emitting displaced wall points on accepted inputs. Painted diagonal
boundaries produce exactly such segments with a moving endpoint that
crosses local Y=0 at the halfway slice; full-face painted walls (fixed
corner endpoints, crossings far apart on the grid) are unaffected.

## Audit: every derived value in the classic FuzzySkin path

Scope: `project_slice/perimeters/classic/fuzzy_skin.rs` plus
`perimeters/fuzzy_skin_noise.rs`, with the dispatch in
`perimeters/fuzzy_skin.rs`. "Port" means the value is carried as a raw
`(f64, f64)` double pair from this slice on; "leave" means no change,
with the upstream reason stated.

| # | derived value | upstream form | decision |
|---|---|---|---|
| 1 | millimetre polyline points (`fuzzy_skin_noise.rs` conversion of scaled-int loop points) | `unscale_(poly[i].x/y())`: `double(coord_t) * SCALING_FACTOR`, a raw double product | **Port**: build raw tuples from `scale.unscale` without `Point2::new` rounding. The product can differ from the grid-snapped value by 1 ulp; upstream keeps the product. |
| 2 | Y=0 anchor crossing | `Vec2d(x_cross, 0)` raw interpolated double | **Port**: store the raw crossing. |
| 3 | fallback anchor vertex (no crossing) | the poly vertex itself (`unscale_` values from row 1) | **Port** representation only: return the row-1 raw tuple of the chosen vertex. Selection unchanged (first minimum wins ties, matching upstream strict `<`; verified for the iterator used). |
| 4 | closest-point projections in the arc search | `pa + seg * t` raw `Vec2d` | **Port**: raw tuple projections, raw squared distances. |
| 5 | anchor arc length result | raw double accumulation | follows rows 1–4; no separate change. |
| 6 | segment split points and loop rotation (`classic/fuzzy_skin.rs::apply_regions`, `append_segment`) | `SplitLineJunction.p` is `Point` (`coord_t` integers) upstream; Ares `split_line` junctions are scaled-int `Point`s | **Leave**: already integer-quantized upstream; no `Point2` is involved on either side. |
| 7 | fuzzified output points | `(seg_perp * scale_(disp)).cast<coord_t>()`: raw double displacement truncated to integers | **Leave**: Ares already computes raw double displacements and casts with `as i64`; no `Point2` is involved. |
| 8 | amplitude, step, perimeter, phase | `unscale_` of `coord_t` thickness/step, per-segment `unscale_(norm)`, raw phase doubles | **Leave**: already raw doubles on both sides; no `Point2` involved. |
| 9 | seeded/coherent noise sample points (`fuzzy_skin_seeded.rs`, outside this slice's files) | upstream sample bases are cast to `coord_t` first, then `unscale_`d for noise evaluation | **Leave (deferred/outside scope)**: inputs there are `unscale_` of integer bases, i.e. already on the integer grid upstream; not part of the classic Ripple anchor path. |

Rows 6–8 are listed so no second manufactured tie can hide in the classic
path: the only quantizing constructor in scope is `Point2::new` in
`fuzzy_skin_noise.rs` (rows 1–4), and all of them port.

## Behavioural requirements

1. Classic Ripple sampling (whole-polygon and masked-segment forms) must
   compute anchor and projections with the same raw-double arithmetic
   steps, in the same order, as `FuzzySkin.cpp` `ripple_anchor_arc_mm`
   and `fuzzy_polyline_ripple`: crossing interpolation with the same
   `t` formula and clamp, leftmost-crossing strict comparison, closest
   point by squared distance with strict `<`, `seg_len * seg_len`
   division form.
2. No other behaviour changes: segment splitting, rotation, sampling
   positions, phase shift, output casting, and admission remain as-is.
   No new refusal is introduced for any currently accepted input.
3. Public end-to-end witnesses slice Native-resaved inputs in both
   lanes with complete ordered-byte comparison (generator line aside):
   a 20mm diagonal-painted prism, a 10x10x5mm diagonal-painted prism,
   and the existing painted cube control. The prism witnesses fail on
   the pre-fix code at the halfway layer and pass after; the cube
   control passes before and after.

## Verification outline

Focused witnesses above in both lanes; the full fuzzy-skin cohort
(classic and Arachne, painted and unpainted, every noise type) in both
lanes with zero pass-to-fail movement; formatting, native and wasm
clippy with all targets, and the Windows-target clippy for the CLI
crate on this base.
