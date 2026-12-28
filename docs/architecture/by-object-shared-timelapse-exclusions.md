# By-object timelapse exclusions for shared print-object copies

## Upstream boundary

`TimelapsePosPicker::pick_pos_for_curr_layer` (`TimelapsePosPicker.cpp:510-553`)
builds the main exclusion area and the path-collision prefix by calling
`collect_object_slices_data` (`:144-189`). For each instance it computes
`higher_than_curr_layer = (layer->object() == obj) ? false : bbox.max.z > z_target`
(`:160`), so only the current layer's object gets the half-clearance expansion
in by-object mode; every other listed object gets the full clearance.

With repeating copies (`--repetitions`) and shared print toolpaths,
`Print.cpp:3155-3180` copies the sourcing object's layers into each clone
(`m_layers = m_shared_object->layers()`). Therefore `layer->object()` for the
clone currently being printed is the **sharing source** PrintObject, not the
clone itself. `GCode.cpp:4714` still appends the printed object pointer once per
copy to `m_printed_objects`, and the rod check (`:197`) skips
`printed_objects->back()`, while both layer-slice collections compare against
the layer's sourcing object.

## Ares destination

`crates/ares-core/src/project_slice/gcode_emit/timelapse_pos.rs::pick_current_layer`
passes the current object to `ObjectExclusions` for the higher-than-current
test. `object_exclusions.rs` now resolves that object to the traversal object
matching `ResolvedPrintObjectConfig::representative` (`effective_config/candidates.rs`,
`project/domain/sharing.rs`), which is the sharing source identity used by the
shared-layer layout. Both the full printed-object exclusion list and the
path-collision prefix use this layer object; rod clearance keeps skipping the
last printed object pointer.

Included: traditional timelapse by-object position picking for shared object
copies and its path-collision prefix. Deferred: smooth all-layer picking,
`get_is_clear_to_x0` (which compares pointers only), and non-shared object
behavior.
