# ARD: Short `other_layers_print_sequence` items

## Upstream boundary

`src/libslic3r/ParameterUtils.cpp:11-35` implements
`get_other_layers_print_sequence(int sequence_nums, const std::vector<int>& sequence)`.
It returns no rows when `sequence_nums == 0 || sequence.empty()` (`:14-15`). Otherwise it
asserts divisibility (`:17`, compiled out in the release build), reserves
`sequence_nums` entries (`:19`), computes `item_nums = sequence.size() / sequence_nums`
(`:20`, integer division, remainder ignored), and builds `sequence_nums` items
(`:22-24`). The item-size assertion at `:26` is also compiled out. Each item reads
`item[0]` and `item[1]` (`:28-29`) and copies `item.begin() + 2 .. item.end()` into the
filament list (`:30`).

Both callers invoke this function unconditionally before consuming layer sequences:
`src/libslic3r/GCode/ToolOrdering.cpp:2941-2945` for the static flush reorder and
`:1812` for dynamic multi-extruder/multi-nozzle grouping. The consumers in
`src/libslic3r/GCode/ToolOrderUtils.cpp:1066` and `:1171` install a custom sequence only
when `get_custom_seq(...)` succeeds and `!custom_filament_seq.empty()`. The size
assertions at `:1074` and `:1179` are compiled out in the release build.

## Undefined behavior and measured Native result

- Item size 1: `item[1]` reads past the one-element vector, then
  `assign(begin() + 2, end())` is a reversed range. On the Linux libstdc++ runtime this
  deterministically raises `std::length_error` with what text
  `cannot create std::vector larger than max_size()`.
- Negative `sequence_nums` with a non-empty vector: `res.reserve(sequence_nums)`
  converts the negative count to a huge `size_t` and raises `std::length_error` with
  what text `vector::reserve`.
- Item size 0 (`sequence_nums > sequence.size()`): `item` is empty and `item[0]` faults
  on a null data pointer. Native terminates with SIGSEGV (`-11`), without stdout,
  stderr, log, or result files.
- Item size 2: `item[0]` and `item[1]` are valid and `item[1..]` stays empty; the
  builder succeeds. The empty custom sequence is skipped by the `:1066`/`:1171`
  non-empty test, so normal ordering is used.
- Non-divisible vectors: the floor-width rows are built and the trailing remainder is
  ignored.

`src/OrcaSlicer.cpp:7280-7285` catches `std::exception` per plate. It logs
`found slicing or export error for partplate <n>` (`:7281`), writes `ex.what()` plus a
newline to stderr (`:7282`), records the upstream slicing failure code (`-100`) in
`record_exit_reson` (`:7284`, implemented at `:535-586`), and exits through
`flush_and_exit(-100)`, which emits the `run found error, return -100, exit...` stdout
line and POSIX status 156. `record_exit_reson` writes `result.json` only when the
selected output directory already exists; an absent directory produces no files.

Both pinned Native execution modes produced the same outcomes for sizes 1, 2, 3, 4,
zero count, empty vector, negative count, non-divisible vectors, and size 0.

## Decision

Ares ports the stable observable result, not the invalid memory access:

1. A shared helper in the tool-ordering module parses
   `other_layers_print_sequence_nums` with `other_layers_print_sequence` for both
   `gcode_emit::tool_ordering::reorder` and
   `gcode_emit::tool_ordering::recommend::filament_group::context`.
2. `count == 0 || sequence.is_empty()` returns no rows before any division or reserve.
3. Negative count with a non-empty sequence returns `SliceError::Slicing` with message
   `vector::reserve`.
4. For positive count, `width = sequence.len() / count` with the remainder ignored.
   Width 1 returns `SliceError::Slicing` with message
   `cannot create std::vector larger than max_size()`. Width 0 returns the same typed
   slicing error (`-100`, POSIX 156). Native's width-0 SIGSEGV is a crash rather than
   the stable error report; Ares defines the structured result as its own behavior for
   this invalid input and does not emulate or compare against the crash.
5. Width 2 or greater builds rows from the first two entries as an inclusive one-based
   layer range and the remaining entries as one-based filament IDs. Rows of width 2
   have an empty filament list. A consumer installs a filtered custom sequence only
   when the filtered sequence is non-empty, matching the upstream non-empty condition;
   the compiled-out assertions are not reproduced, so incomplete or duplicate entries
   do not panic. Existing first-layer, cyclic-order, and reverse last-row precedence are
   preserved.
6. Tool-ordering errors return as `SliceError::Slicing` with the active plate index
   and the existing applied layer height, wall-loop, and sparse-infill-density fields.
   The existing CLI failure mapping supplies `-100`, the `Failed slicing the model...`
   error string, the stderr message, and exit 156. The CLI project-slice diagnostic
   path also logs `found slicing or export error for partplate <n>` for this failure so
   `00000.log` matches `OrcaSlicer.cpp:7281`, without changing unrelated slicing
   errors or the output-sink export path.

## Deferred behavior

The out-of-bounds reads, reversed-range construction, and crash of the C++ mechanism
are not reproduced. Values outside the measured short-item boundary (for example
overlapping range rows beyond the existing reverse lookup, malformed filament IDs, or
non-default CLI operand loading) keep their existing owners and are not changed here.
