# Extra Internal Bridge Region-Zero Flow Resolution (`PrintObject.cpp:4135-4222`)

## Upstream Boundary
- `OrcaSlicer/src/libslic3r/PrintObject.cpp:4115-4266` (`PrintObject::bridge_over_infill`, second internal bridge pass):
  - At `:4136-4138`, Phase 1 sets the trivial-area shrink-expand distance from the layer's first region:
    ```cpp
    if (!layer->regions().empty())
        cache.offset_distance = layer->regions().front()->flow(frSolidInfill).scaled_width();
    ```
  - Because `Layer::regions()` always owns a `LayerRegion` slot for Region 0 even when Region 0 has no slices on `lidx` (for example, when a modifier volume completely covers the cross-section at `lidx` or a multi-part object has only non-zero regions at that height), `cache.offset_distance` always resolves Region 0's solid infill flow width for that layer rather than falling back to `0.0`.
  - Phase 1 (`:4156`) and Phase 2 (`:4204`, `:4222`) then apply `offset_ex(shrink_ex(..., offset_distance), offset_distance)` to `cache.polys`, `overlap`, and `leftover`.

## Rust Destination Boundary
- `crates/ares-core/src/project_slice/prepare_infill/bridge_over_infill/transaction/extra_bridge.rs`:
  - `collect` / `collect_layer` previously read `inputs[layer_index]` (Region 0's materialized `PerimeterInputRecord`) and fell back to `0.0` via `first_region_input.map_or(0.0, ...)` whenever Region 0 had no slice on `layer_index`.
  - When `inputs[layer_index]` is `None`, resolve Region 0's `FillFlowRole::Solid` width directly via `resolve_fill_flow(FillFlowContext::new(...), FillFlowRole::Solid)` using `plan.layers[layer_index]` and `regions[0].as_parts().1`, matching the sibling fallback in `crates/ares-core/src/project_slice/prepare_infill/bridge_over_infill/stage.rs:74-96`.

## Included
- Resolving Region 0's solid infill scaled width via `resolve_fill_flow` when Region 0 has no materialized `PerimeterInputRecord` on layer `layer_index`.
- Preserving exact Region 0 flow selection even when Region 1 overrides `internal_solid_infill_line_width`.

## Deferred
- Parallel execution across layers in Phase 1 and Phase 2 of the second internal bridge pass (order-independent per-layer caches and per-upper-layer writes).
