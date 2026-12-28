# AMF Constellation Objects on Export

## Upstream Source Boundary

- `libslic3r/Format/AMF.cpp:861-889` (`AMFParserContext::endDocument`): a constellation's second and later instances clone the source object through `Model::add_object(const ModelObject&)`.
- `libslic3r/Model.cpp:649-655` (`Model::add_object(const ModelObject&)`): a copied object whose `extruder` is missing or zero gets `extruder = 1`.
- `libslic3r/Format/AMF.cpp:666-677`: each volume keeps `source.object_idx` from the parser (`objects.size() - 1` at parse time), so clones retain the original object's source index.
- `OrcaSlicer.cpp:1969-1978` and `Model.cpp:1896-1919`: the CLI grounds positional objects once at load, before arrangement; arrangement later changes instance poses without a second Z grounding.

## Rust Destination Boundary

- `crates/ares-core/src/project/domain/object.rs` (`clone_without_instances`): seed the copied AMF object's default extruder as `Model::add_object(const ModelObject&)` does.
- `crates/ares-core/src/project/export/geometry/load/build.rs`: fresh AMF parts take their source object/volume/file from volume provenance instead of the object's position in the merged list.
- `crates/ares-core/src/project/export/geometry/load/build.rs` (`finish_plain_load`): AMF geometry is not re-grounded after arrangement because `CliModel::append` already grounded it at load.

## Included Behavior

- `--export-3mf` of `constellation_instances.amf` matches Native's object metadata (cloned object extruder, source object id) and the arranged item transforms, including the exact `z = 0` pose.

## Deferred Adjacent Behavior

- AMF `unit="inch"` flag propagation is covered by the separate AMF inch slice.

- `--export-3mf` merging an AMF constellation with another input keeps each AMF
  volume's `source_provenance.offset` even when its constellation clone shares
  the source mesh key; Native `ModelObject` copies retain every volume's
  `source.mesh_offset` (`Model.cpp:2793-2808`), so all constellation parts emit
  their original `source_offset_x/y/z` rather than zero.
