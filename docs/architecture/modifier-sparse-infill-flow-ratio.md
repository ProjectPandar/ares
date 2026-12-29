# A modifier's sparse infill flow ratio stays on its own infill

## Upstream behavior

`Fill::group_fills` carries the effective role's G-code flow ratio in
`SurfaceFillParams::role_flow_ratio` and includes it in surface grouping
equality (`Fill.cpp:296-356` in v2.5.5). For `erInternalInfill` with
`set_other_flow_ratios` enabled it copies the region's
`sparse_infill_flow_ratio` (`Fill.cpp:1077-1085`). A modifier region therefore
no longer shares one `SurfaceFill` with a base region of a different ratio;
`PrintObject` rebuilds infill on `sparse_infill_flow_ratio` changes
(`PrintObject.cpp:1704-1708`).

## Ares correction

`SurfaceFillParams` gains `role_flow_ratio`, initialized to 1.0, compared by
the fill coalescer, and populated from the region's sparse-infill flow ratio
for sparse internal infill when `set_other_flow_ratios` is enabled.

## Witness

`tests/parity/modifier-sparse-flow-ratio/witness.3mf`: a cube with a modifier
covering its right side setting `sparse_infill_flow_ratio=1.5`, while the
object uses 1.0 and `set_other_flow_ratios=1`. Official 2.5.0 applies the
base ratio to the merged fill; 2.5.5 extrudes the right half at 1.5x.
