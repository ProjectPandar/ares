# As-object-list instance order by model instance list position

## Upstream change

OrcaSlicer v2.5.0 commit `69f66d781` ("By layer: keep As object list copies in
their list order (#17232)", cherry-pick `a620d804e`) rewrites
`sort_object_instances_by_model_order` in `src/libslic3r/GCode.cpp:3313-3339`:

- `GCode.cpp:3315-3323`: with `init_order`, number every `ModelInstance` by its
  position in `print.model().objects` and each object's `instances` list
  (`arrange_order = ++order`). Copies of one object that differ in rotation live
  in separate `PrintObject`s ordered by transformation, so `print.objects()`
  order is not the model list order.
- `GCode.cpp:3326-3331`: build `(ModelInstance*, PrintInstance*)` pairs over
  `print.objects()` and each object's instances, then sort by `arrange_order`;
  the keys are now unique.
- `GCode.cpp:3332-3337`: with `init_order`, renumber this print's instances
  `arrange_order = k + 1` after sorting. The numbering above covers the whole
  model, including other plates.
- `GCode.cpp:3339`: return the sorted `PrintInstance*` sequence.

`Print.cpp:1589` (`layered_print_cleareance_valid`) calls the function with
`init_order = true` during validation; `GCode.cpp:3616,3689` consume the
initialized order for the by-object and by-layer as-object-list paths.

## Ares port

Destinations:

- `crates/ares-core/src/project_slice/gcode_emit/layers/instances.rs`
- `crates/ares-core/src/project_slice/gcode_emit/layers/object_order.rs`

Before this change, `model_order_with_purge` sorted collected instances by model
object index only. Copies of one object shared a key; the stable sort kept the
traversal order of `traversal.objects`, which groups copies by transform and
orders those groups by transform, not by the model instance list. The port adds
the source instance index (position in the model object's instance list) to the
sort key, so every collected instance has a unique key ordered by model object
list then instance list position. `instances::collect` still assigns
`arrange_order = rank + 1` over the sorted print instances, matching the
upstream renumbering of this print's instances to `1..N`. The existing belt
purge tower object priority remains the first key component.

## Scope

Included: ByLayer with `print_order = as_obj_list` arrange_order assignment and
per-tool ordering. Other intra-layer orders and the ByObject path are unchanged.
The fixture `tests/parity/print-order-as-obj-list/rotated-copies-as-obj-list.3mf`
has six copies of object 2 with alternating 90-degree Z rotation plus object 4;
the Native comparison pins the list order.
