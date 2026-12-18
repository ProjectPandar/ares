# ARD: Out-of-range `master_extruder_id`

## Boundary

`master_extruder_id` is a 1-based physical extruder index. Upstream defines it as
a plain `coInt` with default `1` and no range check (`PrintConfig.cpp:6406-6410`).
The valid range is `1..=N`, where `N` is the number of configured physical
extruders/nozzles (`nozzle_diameter.values.size()`). Any value `< 1` (zero or
negative) or `> N` is out of range.

Upstream converts it to a zero-based master without validation at
`GCode/ToolOrdering.cpp:1618` and `:1796` (`master_extruder_id.value - 1`), and
consumes that value in the grouping context and scoring paths
(`FilamentGroup.cpp:322,392-444,420,1269,1372`; `GCodeProcessor.cpp:3194`).

The governing count is the physical extruder/nozzle count, not the filament
count. On a one-nozzle printer only `1` is valid, so `0`, `2`, `-1`, and `99`
are out of range. On a two-nozzle printer `1` and `2` are valid, so `0`, `3`,
`-1`, and `99` are out of range. The same boundary applies to the CLI override
and to the value stored in the project.

## Native outcomes measured in both execution lanes

Both pinned Native execution lanes were measured on stock fixtures with
out-of-range values. For every row the two lanes agree byte-for-byte on exit
code, stdout, stderr, output members, and `00000.log`; the only cross-lane
difference is the elapsed-time value in the successful `result.json`.

### MK4 (one nozzle, non-BBL): undefined behavior

For `master_extruder_id` in `{0, 2, -1, 99}` Native terminates with SIGSEGV
(`-11`), empty stdout and stderr, and only zero-length `00000.log` and
`out/plate_1.gcode.tmp`. This is undefined behavior in
`FilamentGroup.cpp:322,392-444`: the non-BBL path skips the BBL printable
check and the invalid extruder reaches the grouping solver. No stable result
exists; the crash and invalid memory access are not reproduced.

### X1C (one nozzle, BBL): stable right-nozzle grouping error

For `{0, 2, -1, 99}` Native exits `156`, writes
`Grouping error: PLA cannot be placed in the right nozzle\n` to stderr,
`run found error, return -100, exit...\n` to stdout, and
`found slicing or export error for partplate 1\n` to `00000.log`, with no
G-code or result file.

Mechanism: the invalid master names no nozzle.
`LayeredNozzleGroupResult::get_extruder_map` (`MultiNozzleUtils.cpp:319-337`)
bounds-checks the nozzle id and yields extruder id `-1` (serialized 1-based as
`0` at `:334-336`, then converted back to zero-based `-1` at
`GCode/ToolOrdering.cpp:3094`). For BBL printers `ToolOrdering.cpp:3095` calls
`check_filament_printable_after_group` (`:102-115`); the failed printable-mask
test for extruder `-1` selects the right-nozzle message because
`extruder_idx == 0` is false. This matches `SliceError::FilamentHeadGrouping`'s
existing message and `-100/156` mapping (`crates/ares-core/src/slice_error.rs`,
`crates/ares-cli/src/failure/mapping.rs`).

### H2D TPU/PLA (two nozzles, BBL): stable right-nozzle grouping error

For `{0, 3, -1, 99}` Native exits `156`, writes
`Grouping error: TPU cannot be placed in the right nozzle\n` to stderr,
`run found error, return -100, exit...\n` to stdout, and the same per-plate
slicing log line to `00000.log`, with no G-code or result file. The mechanism
is the same BBL printable check with the TPU printable mask.

### H2D all-PLA (two nozzles, BBL): stable success, with one undefined read

For `{0, 3, -1, 99}` Native exits `0` with empty stdout and stderr,
`[WARNING]: the parent path out is not there, create it!\n` in `00000.log`, a
successful `out/result.json`, and `out/plate_1.gcode`. The generated G-code
body (normalized only for the generated-at line, the echoed
`master_extruder_id` value, and the `different_settings_to_system` line) is
identical for all four out-of-range values, in both lanes, and for the
in-range controls `master=1` and `master=2`. The published maps are
`filament_map = 2,1`, `filament_nozzle_map = 1,0`, and
`filament_volume_map = 0,0`.

Mechanism: the grouping solver runs (`GCode/ToolOrdering.cpp:1827-1855`) and
the invalid master never matches a real head (`ToolOrdering.cpp:1722`,
`FilamentGroup.cpp:420`), so every used filament receives a valid label and
the result is valid. For `0` and `-1`, however, Native's signed
`master_ex_id < k` guard passes and reads `groups_count[-1]`/`[-2]` at
`FilamentGroup.cpp:420`; that negative index is undefined behavior in the
mechanism. The observed output is identical across every value and both lanes
and does not depend on the value read. Ares ports the result, not the read,
and performs no negative indexing: when the master is not a valid head in
`0..N`, the master-specific bonus and master preference are skipped.

### In-range controls

In both lanes: MK4 `master=1` exits `0`; X1C `master=1` exits `0`; H2D TPU
`master=1` exits `156` with `Grouping error: TPU cannot be placed in the left
nozzle` and `master=2` exits `0`; H2D all-PLA `master=1` and `master=2` exit
`0` with the same normalized G-code body as the out-of-range rows.

## Decision

1. **MK4 (non-BBL single-extruder; Native undefined behavior): typed slicing
   error.** Reject with `SliceError::Slicing` through the existing
   `-100/156` slicing-error channel (`OrcaSlicer.cpp:7270-7290` and the
   `other_layers_print_sequence` size-zero precedent). Ares exits `156`
   (`return_code -100`) with stderr
   `master_extruder_id out of range\n`, stdout
   `run found error, return -100, exit...\n`, `00000.log`
   `found slicing or export error for partplate 1\n`, a result report with
   `return_code: -100` and `plate_index: 1` when the output directory exists,
   and no G-code. **No Native parity comparison exists for this input**; the
   Native SIGSEGV is recorded in prose only.
2. **X1C and H2D TPU/PLA (BBL; stable Native result): port the Native
   outcome.** Derive the grouping extruder map like Native so an invalid
   nozzle id yields extruder `-1`, and run the BBL printable check on that
   derived map before variant refresh rejects invalid `filament_map` entries.
   Emit the existing `SliceError::FilamentHeadGrouping` with the invalid
   non-zero extruder so the message and `-100/156` exit match Native.
3. **H2D all-PLA (BBL; stable Native result): port the Native result.**
   Carry an invalid master safely through the FilamentGroup context,
   enumeration, kmedoids, and master-preference paths, skipping
   master-specific bonus and preference when the master is not a valid head
   in `0..N` and never indexing with a negative or out-of-range master. The
   solver publishes the valid map and the success output matches Native.

## Verification split

Stable Native rows (X1C, H2D TPU/PLA, H2D all-PLA) are compared against live
Native in the `orca_parity` suite in both lanes. Only the undefined MK4 input
uses an Ares-only nonparity end-to-end CLI test asserting the typed
`-100/156` `master_extruder_id out of range` exit, no panic, and no G-code.
In-range controls keep their existing coverage.
