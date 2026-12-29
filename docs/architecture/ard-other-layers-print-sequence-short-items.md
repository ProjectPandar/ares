# ARD: Short `other_layers_print_sequence` items

## Upstream boundary

v2.5.5 `src/libslic3r/ParameterUtils.cpp:17-48` implements
`get_other_layers_print_sequence(int sequence_nums, const std::vector<int>& sequence)`.
It returns no rows when `sequence_nums <= 0` or `sequence` is empty. Otherwise it requires
`sequence.size() % sequence_nums == 0` and at least three values per group (`begin`, `end`, and one
extruder). A pair that fails either condition is logged as a warning and returns no rows instead of
reading past the group.

`src/libslic3r/GCode/ToolOrdering.cpp` calls the function for the static flush reorder and for
dynamic multi-extruder/multi-nozzle grouping. `ToolOrderUtils.cpp` installs a custom sequence only
when it is non-empty.

## Decision

Ares ports the v2.5.5 validation, not the pre-v2.5.0 undefined behaviour:

1. `gcode_emit::tool_ordering::print_sequence::rows` returns no rows for a non-positive count, an
   empty sequence, a non-divisible length, or a group width below three. It no longer raises
   slicing errors for malformed pairs.
2. `plater::plate_sequences` reads the same valid groups from plate metadata and writes valid
   groups back.
3. `project::domain::slot_references::remap_ranges` keeps the same validity rule before remapping a
   slot reference.
4. The plate's normal ordering is used when the pair is rejected; the rest of the slice, report,
   and output inventory match Native v2.5.5.

The old width-0 and empty-group crash paths are deleted together with their invalid-input errors.
