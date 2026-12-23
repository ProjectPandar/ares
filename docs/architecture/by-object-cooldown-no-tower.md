# By-object cooldown without a wipe tower

## Upstream contract

OrcaSlicer 2.5.0 `src/libslic3r/Print.cpp:3612-3627` clears
`m_tool_ordering` and only builds it in the last `else if` branch when
`print_sequence != PrintSequence::ByObject`. When a print is by object without a
wipe tower, `Print::tool_ordering()` therefore stays empty for the whole print.
`OozePrevention::pre_toolchange` (`src/libslic3r/GCode.cpp:481-514`) reads
`gcodegen.m_print->tool_ordering()`; an empty ordering leaves `is_last_use`
false, so the outgoing tool receives the standby/idle temperature through
`set_temperature` with the `;cooldown` marker instead of temperature zero. The
same tool change on a by-layer print sees the populated ordering and emits the
`S0` cooldown once the tool is no longer used.

## Rust boundary and scope

Port the empty-ordering condition into the Ares tool-transition temperature
path: `project_slice/gcode_emit/tool_transition/temperature.rs` (`pre`). Use the
existing `crate::project::effective_config::usage::has_wipe_tower` activation
that mirrors `Print::has_wipe_tower`. Suppress the per-object `tool_ordering`
only for `print_sequence == ByObject` without a wipe tower; keep by-layer and
tower prints unchanged.

Included: the pre-toolchange cooldown choice for by-object prints with and
without a tool ordering. Deferred: nothing; post-toolchange and tower paths
already match Native.

## Verification

Public Native-backed whole-output parity cases run a two-object, two-tool,
no-tower project by object across Marlin, Klipper and RepRapFirmware, and the
same project by layer as the ordering control. Both Native lanes are run.
