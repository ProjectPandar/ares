# Per-object settings in CLI assembly lists

Upstream OrcaSlicer v2.5.0 is pinned at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

`libslic3r/Format/AssembleList.cpp:151–154` reads `objects[].print_params` as a map of configuration keys to serialized string values. `OrcaSlicer.cpp:963–982` seeds the object's extruder and then deserializes the map into `ModelObject::config`. The ungrouped branch of `merge_or_add_object` copies the object with its config (`:755–758,1008–1009`). STL clones inherit that config and then receive their own manifest filament assignment (`:1014–1040`).

In `crates/ares-core/src/project/domain/assembly`, admit nonempty `print_params` for STL entries whose copies form independent objects (`assemble_index` absent, zero or negative). Apply the map in key order through `options::deserialize_object_model_field`, the same object and region settings decoder used by saved model metadata. Seed the typed region's extruder before applying the map to the first object. Reapply the manifest filament assignment to subsequent copies as the upstream constructor does. Carry the typed settings on `ProjectObject` into the existing arrangement and slicing routes. `OrcaSlicer.cpp:5404–5424` collects arrange polygons from those model instances, and `:5564–5575` translates the fixed placements.

Grouped settings and precedence, `assembled_params`, `height_ranges`, `plate_params`, modifier volumes, additional arrangement flags and print sequence changes are deferred.

## Verification

Slice a synthetic STL with a process preset using two walls. Set `wall_loops` to `"1"` on the list object and use the same list without the override as the control. Repeat for fixed and arranged placements in both Native reference lanes. Confirm the Native override changes the inner walls. Compare exit status, full ordered G-code with the generator stamp normalized, and the complete result report with wall-clock fields normalized.
