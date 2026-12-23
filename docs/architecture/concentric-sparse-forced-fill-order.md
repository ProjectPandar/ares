# Sparse Concentric Forced Fill Order

## Upstream Source Boundary

Pinned upstream commit: OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

| Upstream file & symbol | Responsibility |
| --- | --- |
| `src/libslic3r/Fill/FillConcentric.cpp:27-112` (`FillConcentric::_fill_surface_single` `Polylines` overload) | Classic concentric rings: offset loop generation, corner smoothing (`:76`), `union_pt_chained_outside_in` (`:80`), forced outward reversal (`:82-84`), nearest-point ring split seeded at `(0, 0)` (`:86-92`), multiline expansion (`:95`), `clip_end(loop_clipping)` and validity filter (`:99-109`). |
| `src/libslic3r/Fill/FillConcentric.cpp:115-200` (`FillConcentric::_fill_surface_single` `ThickPolylines` overload) | Arachne dispatch: dense Arachne rings when `params.density > 0.9999f && !params.dont_adjust` (`:130`), otherwise the sparse branch calls the classic `Polylines` overload with the same `params` (`:196-200`) and converts the result with `to_thick_polylines(..., min_spacing)` (`:199`). |
| `src/libslic3r/Fill/Fill.cpp:1008-1014` (`group_fills`) | Assigns `surface_fill.params.fill_order` from `top_surface_fill_order` / `bottom_surface_fill_order` for center-of-surface patterns; the value is not reset per surface, so it leaks to later surfaces in the same layer group. |
| `src/libslic3r/Fill/Fill.cpp:1430-1450` (`Layer::make_fills`) | `params.use_arachne` is true for `ipConcentric`, `ipSpiralInset`, and `ipConcentricInternal` (`:1430-1431`); `params.fill_order = surface_fill.params.fill_order` (`:1450`). |
| `src/libslic3r/Fill/FillBase.cpp:195-224` (`Fill::fill_surface_extrusion`) | Sets `eec->no_sort = true` when `fill_order != Default` (`:202-205`), calls `variable_width` for Arachne thick polylines (`:207-210`), and calls `set_reverse()` on emitted entities when `keep_fill_order` (`:221-223`). |
| `src/libslic3r/Fill/Fill.cpp:1814-1816,1913` (`Layer::make_ironing`) | Concentric ironing creates a default `FillParams fill_params` (`fill_order == Default`) and calls `fill_surface`, so upstream passes `Default`. |
| `src/libslic3r/Fill/Fill.cpp:1647-1680` (`Layer::generate_sparse_infill_polylines_for_anchoring`) | Anchoring constructs a default `FillParams params` (`fill_order == Default`; it is never copied from `surface_fill.params`) and calls `fill_surface`, so upstream passes `Default`. |

## Ares Destination Boundary

- `crates/ares-core/src/fill/concentric_sparse.rs` is the port of the classic
  `Polylines` overload (`FillConcentric.cpp:27-112`). It gains a
  `ProcessSurfaceFillOrder` parameter and reverses the unioned `contours`
  after `union_contours` and before the nearest-point split, matching
  `FillConcentric.cpp:80-84`. Because the reversal happens before the split,
  the `last_pos` chain starts at the innermost ring for `Outward`, matching
  upstream ring order and per-ring start points.
- `crates/ares-core/src/project_slice/fill_entities/concentric.rs:143-160`
  (sparse branch of `append_configured`, reached for non-dense/bridge
  `Concentric` fills) forwards `params.fill_order`.
- `crates/ares-core/src/project_slice/fill_entities/ironing.rs:130` passes
  `ProcessSurfaceFillOrder::Default`.
- `crates/ares-core/src/project_slice/prepare_infill/bridge_over_infill/sparse_anchoring/arms.rs:302`
  passes `ProcessSurfaceFillOrder::Default`.
- The dense Arachne branch (`fill_entities/concentric/generate.rs`) already
  receives `params.fill_order` and stable-sorts rings by `inset_idx`; this
  slice does not change it.

## Callers of `fill_concentric_sparse`

| Ares caller | Upstream fill order passed? |
| --- | --- |
| `project_slice/fill_entities/concentric.rs:143` | Yes. Upstream `Layer::make_fills` sets `params.fill_order` from `surface_fill.params.fill_order` (`Fill.cpp:1450`), and the sparse thick-polylines branch forwards the same `params` into the classic overload (`FillConcentric.cpp:196-200`), which checks `fill_order == Outward` at `:83`. |
| `project_slice/fill_entities/ironing.rs:130` | No. Upstream `Layer::make_ironing` leaves `fill_params.fill_order` at its default `Default` (`Fill.cpp:1814-1816,1913`). |
| `project_slice/prepare_infill/bridge_over_infill/sparse_anchoring/arms.rs:302` | No. Upstream `generate_sparse_infill_polylines_for_anchoring` constructs a fresh `FillParams params` (`Fill.cpp:1647`) and never assigns `fill_order`, so it stays `Default`. |

`project_slice/fill_entities/surface.rs` (support/ironing surface paths) calls
the separate raft `raft/fills/patterns/concentric.rs` helper rather than
`fill_concentric_sparse`; upstream support callers also keep the default fill
order.

## Included and Deferred Behavior

Included:
- Sparse classic concentric ring-order reversal for `fill_order == Outward`,
  including the changed start point of every ring through the pre-split
  reversal, for top/bottom surfaces and for leaked forced order on sparse
  concentric surfaces.
- Unchanged behavior for `Default` and `Inward` (the classic overload only
  reverses for `Outward`) and unchanged dense Arachne handling.

Deferred:
- Concentric ironing and sparse-anchoring concentric only receive `Default`,
  matching upstream; no forced-order witness exists there.
- `fill_entities/concentric.rs` retains its existing dense/thin dispatch,
  multiline offset, `clip_end(loop_clipping)`, and variable-width emission;
  the `seam_gap = 0` closed-loop difference is diagnosed separately.
