# Per-object print sequence in by-object slicing

Native builds each sequential object's `ToolOrdering` with the same
`other_layers_print_sequence`/`other_layers_print_sequence_nums` options used
by the print-wide ordering (`ToolOrdering.cpp:2940-2998,3119-3127`; the
object constructor at `:479-501,506` runs the same reorder). The layer range
is applied to that object's local layer index, so a multi-filament object
under `print_sequence = by object` reorders its extruders per layer just as
the print-wide pass does.

Ares's `reorder::custom_sequences` discarded all configured ranges when the
ordering was object-scoped, so by-object multi-filament objects ignored
`other_layers_print_sequence` and emitted a different tool-change order and
G-code length. Keep the ranges for scoped orderings. W1's by-object tower
planning changes touch `prescan.rs`/`layers/schedule.rs`, not this reorder
range gate.
