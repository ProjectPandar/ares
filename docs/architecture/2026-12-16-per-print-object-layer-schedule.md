# Per-print-object layer schedule sources

## Scope

Upstream assigns shared layers per print object, not per source object.
`Print.cpp:3314-3358` (`is_print_object_the_same`) ignores `layer_config_ranges`.
`Print.cpp:3360-3380` walks print objects in order and gives each one the first
earlier non-shared identical print object as its shared representative; a belt
printer disables sharing. `PrintObject.cpp:3805-3833` and `Slicing.cpp:232-304`
build the representative's layer-height profile from its stored profile or
ranges before the clone copies that representative's layers
(`Print.cpp:3155-3179`).

Consequently, when one source object has several transform groups and those
groups map to different earlier representatives, each group takes its layer
schedule from its own representative. The source object does not retain its own
schedule merely because its groups disagree.

Ares boundary:

- `project/effective_config/grouping.rs` groups instances by print transform.
- `project/effective_config/candidates.rs` assigns each
  `ResolvedPrintObjectConfig.representative` and currently collapses schedule
  sources to one `ResolvedProjectObject.schedule_source_object_index`.
- `project_slice/planning.rs` prepares layer profiles and planned layers.
- `project_slice/capabilities.rs`, `project_slice/raw_intersections.rs` and
  `project_slice/print_height.rs` read the schedule source for validation.

## Decisions

1. Remove the source-object-level `schedule_source_object_index` collapse.
   The schedule source of a print-object group is the source object of
   `print_objects[transform_index].representative`.
2. Planning selects the stored profile, layer ranges and object height per
   transform group from that group's representative source object, while the
   planned object retains its own `(source_object_index, transform_index)`
   identity.
3. Capability and range checks and print-height guards inspect every
   print-object group's schedule source.
4. Resolved range data (`layer_candidates`, `gradient_volume_slots`,
   `all_regions`) remains source-object data. It is copied from an earlier
   source object only when all groups of the source map to the same
   representative source, preserving the existing homogeneous-clone reuse.
   Mixed-representative source objects retain their own range data.
   Belt printers continue to disable sharing.
5. The sharing predicate in `project/domain/sharing.rs` is unchanged.

## Included and deferred

Included: a plain slice witness with two single-instance source objects
carrying 0.1 mm and 0.15 mm ranges and a third source object whose two transform
groups match those two representatives; each group must use its own
representative's schedule. Existing shared-range and profile controls remain.

Deferred: per-group range region data and reuse of representative layer,
perimeter, fill and support geometry for shared clones.
