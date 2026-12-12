# Persistent `initial_filament_id` placeholders

Upstream seeds two names on the persistent placeholder parser
before any custom G-code runs (`GCode.cpp:3768-3769`, inside
`GCode::_do_export`): `initial_filament_id` is the initial
extruder (`initial_extruder_id`) and
`initial_no_support_filament_id` is the first non-support
extruder (`initial_non_support_extruder_id`, from
`ToolOrdering::cal_non_support_filaments`, `GCode.cpp:3640,3674`,
falling back to the initial extruder at `:3698-3703` when no
non-support filament prints). The sets sit in the same block as
the `current_filament_id` / `current_extruder_id` persistent sets
(`:3763-3764`) and the `initial_tool` / `initial_extruder` /
`initial_no_support_tool` / `initial_no_support_extruder` sets
(`:3755-3756`).

`process_layer_change_gcode` (`GCode.cpp:6106`) renders
`layer_change_gcode` through `placeholder_parser_process`
(`:6140`) with a small overlay config; the two names resolve
from this persistent state at every layer change. The same
holds for every other later custom-G-code render: the values
are print-start constants, never refreshed.

Ares snapshots both quantities already
(`InitialFilaments::resolve` in
`gcode_emit/machine/first_filaments.rs` computes `initial` and
the first non-support filament following
`cal_non_support_filaments` semantics). The boundary defect is
in publishing: the shared publish path
(`InitialFilaments::insert`, `first_filaments.rs:91`) binds
`initial_tool` / `initial_extruder` /
`initial_no_support_tool` / `initial_no_support_extruder` and
the `current_*` ids, but neither `*_filament_id` name. Only
`insert_machine` binds them (`first_filaments.rs:153-167`), and
its sole caller is the machine-start config
(`machine/start_config.rs:37`). A `layer_change_gcode`
template referencing either name therefore fails to parse
(`Variable does not exist`, CLI exit 156) where upstream
renders the value.

Fix: publish both names from the shared `insert` path, next
to the sibling persistent sets, and delete the now-redundant
entries from `insert_machine` (`insert_machine` still calls
`insert` first, and keeps its own `current_extruder` /
`filament_extruder_id` / `current_hotend` binds, which are
machine-start renders and are overridden by the writer-state
refresh elsewhere per upstream). No per-render override of
the two names exists upstream: `set_extruder` refreshes only
the `current_*` names (`GCode.cpp:11003-11004`), so no render
site rebinds them. This slice is a rewrite of the upstream
persistent-parser sets at `GCode.cpp:3768-3769` into the
existing Rust destination boundary (`InitialFilaments` +
`refresh_writer_state` in `motion/writer_state.rs:22`);
included behaviour is exactly those two publishes. Existing
Ares scaffolding (the `insert_machine`-only binds) is the
temporary shell this slice replaces. Deferred:
`model_name` derivation (needs 3MF `Title` metadata parsed
at import; separate slice).

Witnesses, whole-G-code comparison through the live CLI/API
seam in both Native lanes (official and seeded replay),
against tracked fixtures with single-key variants of
`layer_change_gcode`:

- `tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf`:
  `[initial_filament_id]` and
  `[initial_no_support_filament_id]` each render `0` at all
  22 layers. Controls `[initial_extruder]`,
  `[current_filament_id]` and `[plate_number]` render
  unchanged and byte-equal.
- `tests/parity/filament-group-flush-mechanisms/x2d_pla_auto_map_first_filament_head1_only.3mf`
  with every object reassigned to the second filament (the
  GUI filament assignment the existing startup-id witnesses
  use): both names render `1` (`initial_filament_id=1`,
  `initial_no_support_filament_id=1`), distinguishing a real
  binding from a constant `0`; the sibling control names
  (`[initial_extruder]`, `[initial_no_support_extruder]`,
  `[initial_tool]`, `[initial_no_support_tool]`,
  `[current_filament_id]`, `[current_extruder_id]`,
  `[plate_number]`) render unchanged and byte-equal.
- The same X2D project with the first filament marked as a
  support filament (`filament_is_support=[1,0,0]`, a
  GUI-reachable saved filament setting): the combined marker
  renders `initial_filament_id=0` with
  `initial_no_support_filament_id=1`, pinning that the
  non-support name is the first non-support filament, not an
  alias of the initial one. This project carries unrelated
  whole-file divergence at its first layer-change render, so
  this witness asserts the marker line and CLI/API equality
  only; the stock and second-filament witnesses above carry
  the whole-G-code comparison.
