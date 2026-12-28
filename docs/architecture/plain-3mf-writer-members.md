# Plain 3MF writer stored members

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:6687-6712`: `_save_model_to_file` writes the layer-height profile, CAD recipe, layer config ranges and brim ear points for every model it saves, independent of the CLI route or whether the model came from a saved project.
- `bbs_3mf.cpp:6749,9079-9132`: the same writer writes `Metadata/custom_gcode_per_layer.xml` when the model carries plate custom G-codes.
- `bbs_3mf.cpp:6839,7883-7944`: the same writer writes `Metadata/cut_information.xml` when objects carry cut identities or connector bindings.
- `bbs_3mf.cpp:7946-7978,7994-8048,8053-8087`: profile, range and brim-ear stores regenerate their text from the loaded model objects by one-based ordinal.

## Rust Destination Boundary
- `crates/ares-core/src/project/export/geometry/plain_labels.rs`: `PlainLoad` carries one `PlainWriterMembers` value holding the regenerated stored members, cut information and plate custom G-code for the writer; no route keeps a second list.
- `crates/ares-core/src/project/export/geometry/load/build.rs` / `load.rs::finish_plain_load`: computes `PlainWriterMembers` once from the composed project before converting objects for the plain writer.
- `crates/ares-core/src/project/export/saved_presets.rs`: hands the carried members to `write_package` beside the existing settings, metadata and plates.

## Included and Deferred Behavior
- **Included:** Layer-height profile, layer config ranges, brim ear points, cut information and custom G-code per layer on the single-plain-3MF and several-inputs plain writer routes; nullable/absent members stay absent.
- **Deferred:** Saved-project mixed-input metadata/source preservation (separate slice), build-item `p:path` admission and empty-mesh STL export.

## Verification
Public-API parity test exports a plain 3MF carrying all five stored member features alone and with a trailing STL, comparing every exported archive member against Native in both lanes.
