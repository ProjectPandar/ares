# Estimated first-layer-time comment

Upstream OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`) reports the
first layer time in the `; estimated first layer printing time` comment, not the start
G-code preparation time (`src/libslic3r/GCode/GCodeProcessor.cpp:1321-1325`, commit
`a6433c4ed99fd234192781199ea6e1f22f050434`: `get_time_dhms(machine.prepare_time)` becomes
`get_time_dhms(machine.first_layer_time)`).

In Ares `crates/ares-core/src/project_slice/gcode_emit/processor/export_stream.rs`
formats that comment from `StreamPass::prepare_time` (the estimate's `prepare`). The
processor already computes the first-layer total as `Estimate::initial_layer_time`
(`processor/estimate/timing.rs`), and `GCodeProcessorResult::initial_layer_time` uses
it in the 3MF `slice_info.config` metadata. The stream pass keeps the estimated first
layer time next to `prepare_time` and prints it in the comment; the `prepare_time`
value still feeds the Bambu model/total time subtraction.
