# Auto-Lift Negative `print_z` Empty Layer Range

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:10726-10737`: `GCode::is_through_overhang` computes the protected Z band for Auto Lift travel checks as:
  - `z_range.second = m_layer ? m_layer->print_z : 0.f;`
  - `z_range.first = std::max(0.f, z_range.second - protect_z);` (`protect_z = 0.4f`).
- `OrcaSlicer/src/libslic3r/Print.cpp:876-893`: `Print::layers_sorted_for_object` collects matching layers per object via `PrintObject::get_certain_layers(start, end, ...)`.
- `OrcaSlicer/src/libslic3r/PrintObject.cpp:4635-4648`: `PrintObject::get_certain_layers` iterates `layers()` in ascending `print_z` order with:
  - `if (layer->print_z < start) continue;`
  - `if (layer->print_z > end + EPSILON) break;`
  When `start > end + EPSILON` (for example on tilted belt prints where `belt_slice_rotation_angle < 0` or `belt_slice_rotation == "y"` yields negative `print_z`, so `z_range.second < 0` while `z_range.first == 0`), the loop emits no layers and `is_through_overhang` returns `false`.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/auto_lift.rs`: `Object::crosses` locates the band with two `partition_point` searches (`first` for `print_z < lower`, `last` for `print_z <= upper`). Guarding `first >= last` before slicing `&self.layers[first..last]` matches upstream's empty-set behavior and eliminates the out-of-order slice panic on negative `print_z` belt layers.

## Included and Deferred Upstream Behavior

- **Included**:
  - Empty-range handling in `Object::crosses` when `lower > upper` (including negative `active_layer_print_z` on tilted belt slices under `x` negative angles and `y` rotation axes, coupled or decoupled).
  - Preserving exact `AutoLift` overhang travel detection for non-negative `print_z` layers.
- **Deferred**:
  - None within `PrintObject::get_certain_layers`'s Z-window filtering; instance shift computation and plate-local transforms remain untouched.
