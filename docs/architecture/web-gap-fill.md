# Web Gap Fill

Gap Fill ports `TriangleSelectorPatch::update_triangles_per_patch`,
`update_triangles_per_patch`'s area rule and `update_selector_triangles` into
`selector/patch.rs`: reachable leaves of one state are grouped into connected
patches over touching subtriangles and propagated neighbours; neighbour states are
collected; patch areas accumulate with the 5 mm² cap; Apply recolours every patch
below `gap_area` to the smallest neighbour state. `PlaterSession::gap_fill` applies
it to all model parts of the object, serialises each changed selector once and
keeps the live selectors. Support and Color share the `useGapFill` slider (0..5,
step 0.2) and Apply button; clicking with Gap Fill selected does not paint. Apply
records one `Gap fill` snapshot.

The reference program extracts `TrianglePatch::is_fragment`,
`TriangleSelectorPatch::gap_area`, `update_selector_triangles` and
`update_triangles_per_patch` verbatim from the pinned `GLGizmoPainterBase.cpp`
through `tools/chain-probe/triangle-paint-cut.py`; `triangle-paint` accepts
`gapFill` actions (gap area 0..5) and the 500 random lists include them alongside
brush, erase and overhang actions.
