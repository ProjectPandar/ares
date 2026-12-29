# OrcaSlicer v2.5.5 walls, slices, shared layers, and regions

This records the v2.5.0 to v2.5.5 behavior ported into `ares-core` for the wall generator,
slicing, shared-layer, and region paths. The upstream source is cited at v2.5.5.

## Spiral vase validation and height ranges

- `Print.cpp:2446-2458` validates spiral vase per print object by its material list, and
  `Print.cpp:2068-2084` replaces the object's extruders with the painted extruders when every
  model-part facet is painted and band cutting is inactive (`Model.cpp:3180-3202`).
  `print/validate.rs` and `project_slice/extruders.rs` implement that helper; the
  perimeter-region compatibility loop is gone.
- `Slicing.cpp:258,308-312` clips height ranges to the uncompensated object height, and
  `PrintApply.cpp:435-464` scales the layer-range intervals by the Z shrinkage compensation
  for non-belt printers. `profile.rs` and `project/effective_config/candidates.rs` mirror both.
- `PrintObjectSlice.cpp:232-247` applies the spiral slicing-mode threshold from the first
  height range holding the model part, even with several ranges. `slicing_mode_intersections.rs`
  selects that range instead of requiring a single layer candidate.
- `Print.cpp:3428-3436` and `Print.cpp:3384-3387` include height-range equality and center
  offsets in the slice-sharing predicate. `project/domain/sharing.rs` compares ranges;
  representative selection in `project/effective_config/candidates.rs` checks the unscaled group
  center through `project_slice/centering.rs`.

## Walls and top surfaces

- `PerimeterGenerator.cpp:645-656,693-705,1751-1776` measures wall length over the top fill
  along the centerline, defines the top fill area as the grown top fills clipped to the fill
  clip, and keeps grazing walls whole. `perimeters/top_wall.rs` builds the clipping polygons
  once per top region; the classic reduction and top-split, and the Arachne top-surface clip
  follow that definition.
- `WallToolPaths.cpp:192-198` computes the intersection-distance guard in double so far
  intersections cannot overflow and replace a vertex. `arachne/wall_toolpaths/outline.rs`
  uses the same double-precision guard.
- `SkeletalTrapezoidation.cpp:390-395` leaves the graph empty when the Voronoi diagram cannot
  be repaired; `SkeletalTrapezoidation.cpp:1935-1940` only joins the next line backwards for
  odd wall lines. `arachne/trapezoidation/builder.rs` and
  `arachne/trapezoidation/transitions/segments/toolpaths.rs` implement both.
- `Flow.cpp:191-201` uses the strand diameter (`2 * sqrt(area / pi)`) for a rounded extrusion.
  `PerimeterGenerator.cpp`/`Print.cpp:2728-2754` validate skin and skeleton line widths only
  for Locked Zag and reject a bridge width only when it is below the layer height. The
  counterparts are `perimeters/flow.rs` and `print/validate/extrusion_width.rs` with its flat
  variant.

## Painting, fuzzy skin, bounding boxes, and edge grid

- `Print.cpp:2068-2084` painted-everywhere extruders also drive shrinkage compensation
  (`PrintApply.cpp:1310-1334`). `project/effective_config/shrinkage.rs` appends support
  extruders first, then takes the painted list or the normal region list.
- `Print.cpp:3265-3278` translates the first-layer slice bounding box for every instance.
  `gcode_emit/footprint/first_layer.rs` merges all copies for the object footprint and
  first-layer center.
- `PrintObjectSlice.cpp:1228-1340,1414-1455` drops X/Y compensation only when fuzzy painting
  moved geometry. `region_slices/painted/fuzzy.rs`, `region_slices/painted/apply/fuzzy.rs`,
  and `compensation.rs` record and consume that flag.
- `PrintObject.cpp:4482-4484` disables fuzzy skin with `Disabled` when its point distance or
  thickness is out of range, so painted fuzzy skin stays off. `options/region_options/normalization.rs`
  sets `ProcessFuzzySkinType::Disabled`.
- `EdgeGrid.hpp:204-209` omits an out-of-grid first cell while continuing to walk into the
  grid. `geometry/edge_grid/raster.rs` follows the same first-cell and walk handling.
