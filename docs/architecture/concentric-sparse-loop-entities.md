# Sparse Concentric Closed Rings as Loop Entities

## Upstream Source Boundary

Pinned upstream commit: OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

| Upstream file & symbol | Responsibility |
| --- | --- |
| `src/libslic3r/Fill/FillConcentric.cpp:196-200` | Sparse `ThickPolylines` overload calls the classic `Polylines` overload and converts rings with `to_thick_polylines(..., min_spacing)` (`:199`). |
| `src/libslic3r/Fill/FillConcentric.cpp:86-92,178-181` | Classic ring split at the point nearest `(0, 0)` leaves the ring closed; `clip_end(this->loop_clipping)` is a no-op when `seam_gap = 0%`. |
| `src/libslic3r/Fill/Fill.cpp:1430-1431` | `params.use_arachne` is true for `ipConcentric`. |
| `src/libslic3r/Fill/FillBase.cpp:207-210` | `variable_width(thick_polylines, params.extrusion_role, new_flow, eec->entities)` is used for `use_arachne` fills. |
| `src/libslic3r/VariableWidth.cpp:228-244` | `variable_width` wraps a converted run whose `paths.front().first_point() == paths.back().last_point()` in an `ExtrusionLoop` (`:238-239`), otherwise emits `ExtrusionPath`s. |
| `src/libslic3r/Polyline.cpp:61-65` | `Polyline::clip_end(0)` is a no-op (`while (distance > 0)`). |
| `src/libslic3r/GCode.cpp:8543-8549` | `GCode::extrude_loop` splits non-perimeter loops at the point nearest the current nozzle (`loop.split_at(last_pos, false)`). |
| `src/libslic3r/ExtrusionEntity.cpp:330-345` | `ExtrusionLoop::clip_end` is a no-op for zero seam gap. |
| `src/libslic3r/Fill/Fill.cpp:1814-1816,1911-1925` | Concentric ironing uses `f->fill_surface(&surface_fill, fill_params)` (classic `Polylines` overload) and `extrusion_entities_append_paths`, not `fill_surface_extrusion`/`variable_width`. |
| `src/libslic3r/Fill/FillBase.cpp:131-150` | `Fill::fill_surface` dispatches to the classic `Polylines` overload; `fill_params.use_arachne` is not consulted. |
| `src/libslic3r/ExtrusionEntity.hpp:608-617` | `extrusion_entities_append_paths` wraps every polyline in `ExtrusionPath` (or `ExtrusionPathOriented`), never `ExtrusionLoop`. |

## Ironing Answer

Upstream `Layer::make_ironing` (`Fill.cpp:1911-1925`) calls
`f->fill_surface(&surface_fill, fill_params)`, which returns `Polylines`
through the classic `FillConcentric::_fill_surface_single` overload
(`FillBase.cpp:131-150`), and then calls
`extrusion_entities_append_paths` (`ExtrusionEntity.hpp:608-617`). That
helper always creates `ExtrusionPath`, even when the polyline's first and
last points coincide. Therefore concentric ironing emits **paths**, not
loops, even with `loop_clipping = 0`. Ares `fill_entities/ironing.rs`
already emits `FillExtrusionEntity::Path` after
`fill_concentric_sparse`; it stays unchanged in this slice and needs no
new loop case.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/fill_entities/concentric.rs:140-168`
  (sparse branch of `append_configured`) currently computes the constant
  width and calls `append_sparse_paths`, which always builds
  `FillExtrusionEntity::Path`. It is replaced by the same conversion the
  dense branch uses:
  `variable_width::convert_with_role(&to_thick_polylines(polylines, spacing
  as f64), params.flow, scale, materialized_role)`, followed by the
  existing `flow_ratio` pre-bake on every `GapFillEntity` path, forced-order
  `can_reverse = false` on `GapFillEntity::Path`, and wrapping each result
  in `FillExtrusionEntity::VariableWidth`.
- `fill_entities/concentric.rs:224-237` (dense Arachne branch) already uses
  `variable_width::convert_with_role` and is unchanged.
- `fill_entities/gap_residual.rs:146-154`, `gap_residual/insert.rs:56`,
  `perimeters/classic/gap_extrusion.rs:146`,
  `perimeters/classic/materialize/tree.rs:11`,
  `fill_entities/spiral_inset.rs:87-105`, and
  `fill_entities/concentric.rs:71-79` already route closed thick polylines
  through `variable_width::convert*`, so they already produce loops.

## Included and Deferred Behavior

Included:
- Sparse Concentric rings with `seam_gap = 0%` now become
  `GapFillEntity::Loop` when closed and are split nearest the current
  nozzle at G-code emission (`motion.rs:239-259`), matching
  `VariableWidth.cpp:238-239` and `GCode.cpp:8549`.
- Open rings (including nonzero `seam_gap` clipping and the multiline
  expansion when it opens a ring) remain `GapFillEntity::Path`, matching
  `VariableWidth.cpp:240-243`.
- The existing role mapping, flow width, `flow_ratio` pre-bake, `no_sort`,
  and forced fill order behavior are preserved.
- `cube_gap0`'s `F1309` vs `F1389` difference follows from the loop split:
  the nearest-nozzle loop start keeps the travel below
  `retraction_minimum_travel`, removing the extra retract/wipe that
  changes the cooling-buffer layer-time adjustment.

Deferred:
- Concentric ironing remains path-based (upstream does not call
  `variable_width` there).
- No change to dense Arachne, gap fill, thin walls, or spiral inset
  conversion code; they are covered by regression tests.
