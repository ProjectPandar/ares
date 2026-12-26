# Sequential By-Object Overridable Gating and Model-Order Seeding

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:509, 846-890`: the per-object `ToolOrdering(const PrintObject&, unsigned int, bool)` constructor sets `m_print_config_ptr = &object.print()->config()`, so `collect_extruders` gates perimeters and fills through `wiping_extrusions().is_overriddable_and_mark(...)` in `PrintSequence::ByObject` just as in `PrintSequence::ByLayer`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:3616, 4640-4663`: sequential export orders objects with `sort_object_instances_by_model_order(print)` and chains `final_extruder_id` into each subsequent `ToolOrdering(object, final_extruder_id)` in that model order.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/collect.rs` (`object`): remove the `print_sequence != ByObject` bypass so `flush_into_objects` and `flush_into_infill` overridable gating applies in `ByObject` mode as well as `ByLayer`.
- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/sequential.rs` (`build`, `model_order`) & `tool_ordering/filament_group/sequential.rs` & `layers/schedule.rs`: share `model_order(traversal, instances, object_count)` and seed sequential `ToolOrdering` in model order while storing each finished ordering at its storage index `scoped[object]`.

## Included

- Applying `is_overriddable_and_mark` wall and fill gating in `ToolOrdering::collect_extruders` for `ByObject` prints, allowing a fully overridable object to inherit the previous object's trailing extruder when seeded.
- Chaining `seed_extruder` across sequential objects in `model_order` rather than raw `0..objects.len()` storage order.

## Deferred

- `GCode.cpp:4648` re-planning when an object has multiple instances and `tool_ordering.first_extruder() != final_extruder_id` across copies of the same object.
