# Painted filament states in the project extruder set

## Upstream boundary

`Print::object_extruders()` (`Print.cpp:689-703`) collects the printing
extruders of every object: first each region's configured selectors
(`PrintRegion::collect_object_printing_extruders`, `Print.cpp:79-118`,
capped to the configured filament count), then
`append_model_object_extruders()` (`Print.cpp:706-727`) for every model
object, followed by `sort_remove_duplicates`.

`append_model_object_extruders()` loops each `ModelVolume::get_extruders()`
(`Model.cpp:2713-2743`): printing volume types only, painted facet states
above state 0 from `mmu_segmentation_facets.get_facets`, and the volume's
base `extruder_id()`; it then adds every positive layer-range `extruder`
value (`Print.cpp:716-726`). Painted and range extruder IDs are not capped to
the configured filament count (`Model.cpp:2735-2741`, `Print.cpp:722-724`).

The resulting `Print::extruders(false)` set is what `GCode.cpp:3639-3649`
passes to `set_extruders` for by-object prints; a painted state above the
configured count therefore makes the writer have multiple extruders and
`GCode::set_extruder` (`GCode.cpp:10990ff`) emits `change_filament_gcode`
before the first filament start code. `Print::extruders(false)` is also the
candidate set used by tool ordering and chamber/skirt temperature queries.

Included: painted facet states and layer-range selectors in the resolved
per-object/print extruder lists, with uncapped painted coordinates.
Deferred: the actual painted facet routing (already ported) and by-layer
print ordering changes; by-layer output of existing painted projects must
stay equal.

## Ares boundary

`crates/ares-core/src/project_slice/extruders.rs::collect_project_object_extruders`
is the single source of the per-object list. It adds each eligible volume's
painted states (`ProjectMesh::mmu_segmentation_facets.used_states()`, indices
1..) and each object layer-range positive `extruder` value, keeping the
existing capped region selectors and volume base filament fallback.

Consumers that already derive from it: `tool_ordering/collect.rs::print_extruders`
(and its `state.rs` by-object registered-extruder, `machine/temperature.rs`
and `skirt/generate.rs` callers), `tool_ordering.rs` candidates,
`planning.rs`, `profile.rs`, `validation.rs`, `layer_gcode.rs`,
`placeholders.rs`, `support_material/exclusion_volumes.rs` and
`support_material/project.rs`.
