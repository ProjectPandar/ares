# By-object prime tower grouping

## Upstream behavior

`Print::process` plans the prime tower in `psWipeTower`
(`Print.cpp:3688-3712` v2.5.5). `Print::has_wipe_tower()` gates whether
`Print::_make_wipe_tower` (`Print.cpp:5325-5340`) constructs the print-wide
`ToolOrdering(print, -1, is_type2)` and calls `sort_and_build_data`. In
by-object mode that print-wide ordering exists only when a tower is planned;
otherwise there is no print-wide grouping or map write-back before the
per-instance listing pass at `psSkirtBrim` (`Print.cpp:3750-3800`).
`Print::_make_wipe_tower` collects the whole print's layers, including the
`MultiAsSingle` custom layer tool-change switches (`ToolOrdering.cpp:594-610`).

`ToolOrdering::sort_and_build_data` (`ToolOrdering.cpp:3105-3146`) has
`not_sequential = print_sequence != ByObject || objects().size() == 1`. With
one PrintObject the static grouping engine runs on the print-wide layer set
and writes back maps; with several PrintObjects in by-object mode the engine is
skipped and the ordering wraps the existing config map without write-back.
`WipeTower` uses the print-wide ordering's layered nozzle result because the
by-object print-level listing result is not published until `psSkirtBrim`.

The separate `psSkirtBrim` pass collects one unsorted
`ToolOrdering(object, initial_extruder_id)` listing per instance
(`Print.cpp:3753-3765`) and feeds it to
`get_recommended_filament_maps` (`Print.cpp:3798`). Its published maps and
config write-back feed the G-code header, placeholders, and export orderings.
The planned tower footprint is still part of
`Print::first_layer_wipe_tower_corners` (`Print.cpp:4551-4590`) and therefore
changes the `G29 A1/A2` area even when the sequential export later suppresses
printing the tower.

`DynamicPrintConfig::normalize_fdm_2` (`PrintConfig.cpp:10515-10544`) receives
`Print::num_object_instances()` (`Print.cpp:808-814`). Package C2 already
passes `GroupedPrintObjects::printable_instance_count` in
`project/effective_config/phases.rs`, so two copies by object have
`enable_prime_tower` disabled without any change from this branch.

## Ares boundary and correction

`gcode_emit/tool_ordering/recommend.rs::build_recommended` is the print-wide
`ToolOrdering` shell. For by-object prints it checks whether a tower is
requested (`wipe_tower::requested`/`has_wipe_tower`). Without a planned tower
it goes directly to the listing grouping pass as before. With a planned tower
and one PrintObject it runs the ordering grouping pass on the full print-wide
layer set (including write-back); with several PrintObjects it takes the
`ToolOrdering::sort_and_build_data` static-map branch (no grouping engine and
no write-back). `gcode_emit/layers/schedule.rs::build` prepares and generates
the tower while that ordering state is current, then only when the full
ordering pass ran calls `process_sequential_grouping` to run the separate
listing pass that restores the final `psSkirtBrim` config views, published
maps, process nozzle assignments, and scoped orderings before export
scheduling. By-layer prints keep their single ordering pass.

## Witness matrix

`tests/parity/nozzle-flush-dataset/D1.3mf` patched to X2D, prime tower
enabled at (30,30), with/without a `Metadata/custom_gcode_per_layer.xml`
`ToolChange` at Z=2, one or two instances, and `by layer`/`by object`. The
parity test compares the `enable_prime_tower`, `filament_map`,
`filament_nozzle_map` config lines and both `G29 A1/A2` lines against 2.5.5
for all eight cases. The wider proof is the coordinator `gmat` matrix
(`byobj-cases.jsonl`, `byobj-mixed2.jsonl`, `heads.jsonl`, and the by-object
rows of `options-255.jsonl`) run against official 2.5.5.
