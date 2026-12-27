# AvoidCrossingPerimeters Perimeter Spacing and Width Averages

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode/AvoidCrossingPerimeters.cpp:479-488`
  (`get_default_perimeter_spacing`): average of
  `float(scale_(nozzle_diameter.get_at(id)))` over `object_extruders()` of the
  current print object, not over every printer nozzle.
- `OrcaSlicer/src/libslic3r/GCode/AvoidCrossingPerimeters.cpp:490-575`
  (`get_perimeter_spacing`, `get_perimeter_spacing_external`,
  `get_external_perimeter_width`): sum the already-scaled integer values
  (`flow.scaled_spacing()` / `flow.scaled_width()` for `frPerimeter` /
  `frExternalPerimeter`) as `float`, only over regions whose `slices` are
  non-empty, and divide by the region count as `float`. With no non-empty region
  the fallback is `get_default_perimeter_spacing` of the layer's object.
- External routing averages `get_perimeter_spacing_external` over all objects
  with a layer at the print z; its fallback is still the current layer object's
  default spacing. The result is used directly as scaled units by `expand`,
  `inner_offset`, and the router search radius.

## Ares Destination Boundary

- `project_slice/perimeters/classic/traversal.rs`: return scaled `f32`
  averages over non-empty region slices and keep the external sum/count in
  scaled units.
- `project_slice/gcode_emit/layers/group.rs`, `entry.rs`,
  `support_entry.rs`: keep `perimeter_spacing`/`external_perimeter_width` and
  `chunk_spacing` in scaled units; compute the fallback from the current
  object's `object_extruders()` with the untruncated scaled nozzle diameter.
- `motion/path/avoid_crossing.rs` and `boundary.rs`: consume the scaled values
  without scaling/truncating them a second time.

## Included and Deferred Behavior

- **Included**: `p2862` (`curved_overhang.stl`, TwoTrees SP-5 Klipper 0.4
  nozzle, 0.08mm Extra Fine @TwoTrees, Generic PLA @System): the tiny top layer
  at Z1.72 now goes directly to `G1 X155.043 Y155` without the extra
  `X155.173 Y155.059` / `X155.166 Y155.072` detour; all non-comment output
  matches Native.
- **Deferred**: the belt negative-volume witnesses still differ only at
  `G1 X93.62 Y2.662 Z111.576` vs `Y2.691`; safe-zone inset and
  `any_expolygon_contains` differences remain in their own slice.
