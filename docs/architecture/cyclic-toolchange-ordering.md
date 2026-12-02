# Cyclic toolchange ordering

OrcaSlicer v2.5.0 `GCode/ToolOrdering.cpp:2837–2855` parses the
comma-delimited `toolchange_cyclic_order` as one-based filament IDs. It
ignores malformed, repeated and out-of-range IDs. The cyclic mode visits
active filaments in the authored order, followed by unlisted active
filaments in ascending ID order. An empty order visits every active filament
in ascending order.

`ToolOrdering.cpp:2952–3009` supplies the cyclic sequence through the custom
sequence callback used by flush reordering. A matching explicit layer range
wins over cyclic for later layers, with the last matching range winning. On
the ordinary by-layer path, the first layer retains its resolved adhesion or
custom order unless `toolchange_cyclic_first_layer` is enabled. The sequence
constrains tool ordering before tower partitioning, including the reorder pass
after insertion of a dedicated tower filament.

Use the existing typed options and custom-sequence hook in
`gcode_emit/tool_ordering/reorder.rs`. The two-tool Snapmaker J1 witness
checks Default, ascending cyclic, a partial authored order with ignored
entries, first-layer opt-in, and precedence of a custom layer range. Verify
object order and compare complete Native, public API and CLI output in the
Official and Seeded lanes.
