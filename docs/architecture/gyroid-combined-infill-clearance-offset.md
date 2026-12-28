# Combined infill clearance offsets one expolygon at a time

Status: implemented (`prepare_infill/combine_infill/process.rs`).

`PrintObject::combine_infill` (`PrintObject.cpp:5049-5082`) builds the clearance
polygons for the multi-layer infill intersection as:

```cpp
for (ExPolygon &expoly : intersection)
    polygons_append(intersection_with_clearance, offset(expoly, clearance_offset));
```

Each `intersection` expolygon is grown on its own and appended to a polygon
list; neighbouring grown polygons are not united first. The later
`diff_ex(internal, intersection_with_clearance)` and
`intersection_ex(internal, intersection_with_clearance)` therefore clip
against the list of individual offsets, leaving the overlapping internal edges
intact.

Ares previously called `offset_expolygons(&intersection, ...)`, passing the
whole intersection as one Clipper2 offset group. That united touching grown
neighbours before rounding their corner points to the integer grid, splitting
edges at the new corners and moving later clipped points by 1-2 scaled units.
On the `wall-generator-arachne/x1c-wall-generator-arachne.3mf` witness with
`sparse_infill_pattern=gyroid` and `infill_combination=1`, layer 32 gained a
one-unit contour difference and layer 49 fill paths shifted by 1-2 units; the
arc emitted from one shifted path then rounded `J-.893` instead of `J-.894` at
line 72420.

`combine_group` now calls `offset_expolygon_refs_paths` once per expolygon and
appends the results in order to one `Vec<Polygon>`, matching the upstream
`offset(const ExPolygon&)` overload (`ClipperUtils.cpp:628-629`, which uses
`c2_expolygons_offset` and `c2_to_polygons`). `rewrite_layer` clips with
`difference_ex_polygons` / `intersection_ex_polygons`, the polygon-clip
overloads for the ununited list.

## Same-pattern check

- `PrintObject.cpp:2474` (`voids`): the consumed external-surface rewrite uses
  region expansion zones rather than a per-surface offset-append list; no
  group-offset counterpart to change.
- `Support/SupportCommon.cpp:429,432` (brim): `support_material/adhesion.rs`
  already offsets each expolygon's contour/expolygon individually before
  `union_polygons_paths`.
- `Support/SupportMaterial.cpp:3391` and `Support/TreeSupport.cpp:2106`
  (trimming): `support_material/trim_object.rs` and
  `support_material/tree/non_organic/drawing/trimming.rs` already offset each
  object expolygon individually; their bottom-bridge offsets take the whole
  bottom-bridge list in both programs.
- `MultiMaterialSegmentation.cpp:2220`: `region_slices/painted/preprocess.rs`
  already offsets each surface individually before unioning.
- `LayerRegion.cpp:705-712`: Ares' `prepare_infill/external_surfaces` unions
  surface kinds into expansion zones and runs the region-expansion merge; it
  does not have a list-wide per-surface `offset_ex` loop.
- `Brim.cpp:611-657`: `gcode_emit/brim.rs` and the brim generators handle each
  expolygon separately; no list-wide offset group was found.
