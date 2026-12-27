# Damaged Project Reader Error Codes Match Native

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Model.cpp:493-498`, `OrcaSlicer.cpp:1999-2002`: a model load failure is reported as `CLI_DATA_FILE_ERROR` (250) with `<input>: Loading of a model file failed.`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:3750-3755,4361-4392`: a mesh triangle whose vertex is missing and a component whose object is missing abort the 3MF model load with that failure.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:3414-3475`: `custom_gcode_per_layer.xml` uses `boost::property_tree::read_xml` and `get<int>`; a non-numeric `id` throws `conversion of data to type "int" failed` (250 with the input path).
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:3053-3106`: `layer_config_ranges.xml` uses `boost::property_tree::read_xml`, `get_child("objects")` and `get<double>`; a malformed bound throws `conversion of data to type "double" failed`, a missing root throws `No such node (objects)`, and repeated root elements leave the first `<objects>` tree in use.

## Rust Destination

- `crates/ares-core/src/project/model_xml.rs` (`Mesh::validate_indices`) and `project/load/graph.rs` (`ModelGraph::object`): wrap missing-vertex and missing-object errors as `SliceError::ModelRead`, which the CLI reports as 250 `Loading of a model file failed.`.
- `crates/ares-core/src/project/plate_custom_gcodes.rs`: property-tree number errors use Native's `conversion of data to type "int"/"double" failed` detail.
- `crates/ares-core/src/project/layer_config_ranges.rs`: reject missing `<objects>` with `No such node (objects)`, map bounds to the Native double detail, and read only the first `<objects>` root when a duplicated document follows.
- `crates/ares-cli/src/failure/report.rs` (`custom_gcode_xml_detail`): carry both custom-G-code and layer-range XML details through `invalid_model_input_detail` so the CLI exits 250 with the input path and detail.

## Included Behavior

- Missing vertex/object model errors, custom G-code numeric conversion errors, layer-range bound errors, missing layer-range root, and duplicated layer-range root match Native's exit code and stderr on all four routes.

## Deferred Behavior

- Boost XML syntax error wording (`<unspecified file>(line): expected ...`) for truncated custom-G-code and layer-range XML remains a known stderr-only difference.
- `Metadata/plate_1.json` failures remain untouched (W30 removes that reader).
- `Metadata/model_settings.config` object id `" 2 "` with an unmatched transform still defers saved 3MF export in one several-plates case.
