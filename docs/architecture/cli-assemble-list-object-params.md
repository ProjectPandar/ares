# Per-object settings in CLI assembly lists

Upstream OrcaSlicer v2.5.0 is pinned at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

`libslic3r/Format/AssembleList.cpp:151–154` reads `objects[].print_params` as a map of configuration keys to serialized string values. `OrcaSlicer.cpp:963–982` seeds the object's extruder and then deserializes the map into `ModelObject::config`. The ungrouped branch of `merge_or_add_object` copies the object with its config (`:755–758,1008–1009`). STL clones inherit that config and then receive their own manifest filament assignment (`:1014–1040`).

In `crates/ares-core/src/project/domain/assembly`, admit nonempty `print_params` for STL entries whose copies form independent objects (`assemble_index` absent, zero or negative). Apply the map in key order through `options::deserialize_object_model_field`, the same object and region settings decoder used by saved model metadata. Seed the typed region's extruder before applying the map to the first object. Reapply the manifest filament assignment to subsequent copies as the upstream constructor does. Carry the typed settings on `ProjectObject` into the existing arrangement and slicing routes. `OrcaSlicer.cpp:5404–5424` collects arrange polygons from those model instances, and `:5564–5575` translates the fixed placements.

## Grouped settings

`OrcaSlicer.cpp:963–982` decodes each member's `print_params` before merging (`:1008–1009,1038–1042`). A positive `assemble_index` creates one `assemble_N` per plate. The first member seeds the new object's configuration (`:734–743`). Later members reuse that object without replacing its configuration; each member contributes its volumes in order, with the member's effective extruder copied to the volumes (`:745–752`). STL copy filament assignment still takes place before merging (`:1025–1042`).

`libslic3r/Format/AssembleList.cpp:171–179,197` reads `plates[].assembled_params` as records keyed by `assemble_index`, retaining the first record per index. Once all members have been merged, `OrcaSlicer.cpp:1049–1068` looks up each merged object's record and applies its `print_params` in key order to the existing object config. Thus the group map replaces keys set on the first member and leaves other settings intact. Records that do not name a merged object do not apply. Group settings do not rewrite the volume extruders already assigned at merge time.

In `crates/ares-core/src/project/domain/assembly`, use the same `options::deserialize_object_model_field` decoder for member and group maps, updating the typed object and region settings after the merge. Fixed and arranged placements consume the same assembled model. Object and group `height_ranges`, `plate_params`, modifier volumes, additional arrangement flags and print sequence changes remain unsupported.

## Verification

Slice a synthetic STL with a process preset using two walls. Set `wall_loops` to `"1"` on the list object and use the same list without the override as the control. Repeat for fixed and arranged placements in both Native reference lanes. Confirm the Native override changes the inner walls. Compare exit status, full ordered G-code with the generator stamp normalized, and the complete result report with wall-clock fields normalized.

For grouped settings, slice two STL members of one positive index. Use the same geometry in all five variants: no overrides; first-member `wall_loops="1"` and later-member `wall_loops="2"`; later-member-only `wall_loops="1"`; group-only `wall_loops="1"`; and first-member `wall_loops="1"` with group `wall_loops="2"`. Native must emit no inner walls for the first-member and group-only variants and retain the process preset's inner walls for the other three. Check fixed and arranged placement in both reference lanes, including the complete output inventory and the normalized outputs above.
