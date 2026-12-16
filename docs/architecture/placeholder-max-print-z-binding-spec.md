# max_print_z integer-ceiling binding

## Upstream source and audit

OrcaSlicer `src/libslic3r/GCode.cpp:3962-3968` computes the maximum object
layer print_z and stores `max_print_z` as ConfigOptionInt(ceil(maximum)).
This is the only max_print_z binding in GCode.cpp; later start/end templates
reuse shared parser state. End dynamic config :3470-3493 independently
sets floating max_layer_z, not max_print_z. These are distinct placeholders.

Rust has three writes to max_print_z:
- placeholders.rs::insert_runtime_placeholders via base_config computes the
  maximum object height across all objects but currently stores Number.
- machine/start_config.rs::self_start_config calls base_config then overwrites
  max_print_z with first object's raw height; not a distinct upstream binding.
- finish.rs::append calls base_config then overwrites max_print_z with floating
  max_layer_z; not a distinct upstream binding.

All three represent the ONE shared upstream binding, not three upstream
phases. Rust destination is the existing shared base_config/runtime-placeholder
helper; retain one max_print_z computation and insertion there, as Integer of
the ceiled height. Remove both redundant overwrite sites. No new helper or
parallel computation is needed because base_config is already the shared
helper used by start/end. Existing traversal-based height computation is a
temporary geometry compatibility shell; this slice changes binding type/ceil
only and does not redesign layer scheduling or geometry.

## Physical layer source

`max_print_z` reads the maximum physical layer `print_z` across all print
objects (`GCode.cpp:3962-3968`, `Layer.hpp:149-152`). `print_z` is an
unscaled printing coordinate and includes the raft offset
(`PrintObjectSlice.cpp:88-90`) and the belt global Z offset
(`PrintObjectSlice.cpp:994-1041`); it is not a sum of layer heights or
region-layer records.

Rust exposes each print object's planned physical layers through
`PreparedPostClassicTraversal::physical_layers()`. Their `print_z` already
includes the raft offset (`layers.rs`) and the belt offset
(`raw_intersections.rs`). Compute the maximum `print_z` over every object's
physical layers, fold to the maximum across objects, and keep the single
`Value::Integer(max_print_z.ceil())` insertion in
`placeholders.rs::base_config`. Multi-region objects share one physical
layer sequence and have multiple region-layer records, so only the physical
layers are authoritative.

Update the stale `GCode.cpp:2968-2973` citations in the test documentation
and source comment to `GCode.cpp:3962-3968`.

## Scope and E2E acceptance

Do not change max_layer_z or geometry/Z arithmetic. No deps, fallback or
output constants. Start/end retain all unrelated bindings.
Real official-exported INPUT3MF control comment `{ceil(max_print_z)}` and
positive `{max_print_z}` in GUI machine_start_gcode exercise the 1.2mm model.
Shared Native stream comparator must pass control and fail positive before
implementation (Native2/Ares1.2 line27), then pass both official/seeded modes.
Existing generated-by normalization only.
