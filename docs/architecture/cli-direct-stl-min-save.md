# Minimum-save sliced 3MF from direct STL

For one STL with explicit machine, process, and filament presets, `--slice 0`, an existing `--outputdir`, and an `--export-3mf` basename, `--min-save` publishes the minimum sliced archive alongside `plate_1.gcode` and `result.json`. The two action orders produce the same artifacts. The report records selector `0` and completed plate ID `1`. Loose G-code and the success report match a full save after the established producer and timing normalization. The G-code member contains the same bytes as the loose file, with a matching MD5 member.

## Native writer

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) defines the option in `libslic3r/PrintConfig.cpp:12804–12807`. `OrcaSlicer.cpp:1589–1591` reads it before the action loop, and `:8081–8086` forwards it to the sliced archive publisher. At `:8402–8403` the publisher adds `SaveStrategy::SkipModel` to the existing strategy. `libslic3r/Format/bbs_3mf.cpp:6328,7404,7437,7465,8305,8575,8617` applies that strategy to the split model and its relationship member, the root model resources and build, and object, instance, and assembly records in model settings.

The direct STL cube and explicit Bambu Lab X1 Carbon presets leave eleven members in both Native lanes. In archive order they are `[Content_Types].xml`, `Metadata/plate_1.json`, `3D/3dmodel.model`, `Metadata/project_settings.config`, `Metadata/plate_1.gcode.md5`, `Metadata/plate_1.gcode`, `Metadata/_rels/model_settings.config.rels`, `Metadata/model_settings.config`, `Metadata/slice_info.config`, `Metadata/filament_sequence.json`, and `_rels/.rels`. The root model has empty resources and build elements. Model settings retain the plate record. The other nine normalized member payloads match the full archive.

## Rust scope and verification

Admit minimum save in `ares-cli/src/export_3mf.rs` on the scoped direct STL publication route. Pass the flag through the completed slice to `ares_core::export_sliced_3mf`, which uses the same SkipModel package writer as the saved-project route. Reuse the existing processed G-code for both destinations. The no-export parser difference, archive-only exports, other selectors, and multiple inputs are deferred.

Test both action orders against official and seeded Native with identical argv. Compare the complete minimum archive using the existing sliced archive comparator, including member order, payloads, and checked ZIP header fields. Compare the complete loose G-code, verify the raw embedded G-code matches it, and compare the full timing-normalized report and output inventory. The full-archive, archive-only, and plain-slice controls use the existing tests.
