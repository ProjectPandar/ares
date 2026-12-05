# Normalize legacy options before composing manifest-backed presets

## Source boundary

This slice ports the order of vendor preset deserialization and inheritance in OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/PresetBundle.cpp:8424–8435` reads each vendor subfile into its own `entry.config_src`. `src/libslic3r/Config.cpp:978–989,600–621` passes strings through `ConfigBase::set_deserialize`, which runs `handle_legacy` on that document's options before assignment.
- `src/libslic3r/PresetBundle.cpp:7797–7839` then applies the parsed config over the resolved parent or collection defaults. The canonical keys carry the precedence of the documents that authored them.
- The CLI system-file path uses this loader through `src/OrcaSlicer.cpp:2118–2157` and `src/libslic3r/PresetBundle.cpp:618–641,677–685`. It does not assemble an unparsed map from the defaults and all the source files.

The Rust destination is `LoadedPresetSources::populate` in `crates/ares-core/src/profiles/catalog/source_records.rs:260–289`. It currently inserts collection defaults, extends them with each layer's raw fields, and supplies that flattened map as a direct record. The later normalization in `Catalog::merge` receives only one map, so a default canonical key can shadow an authored alias from an ancestor.

## Required order

Apply the existing `ProjectSettingsRaw::handle_legacy` normalization used by `Catalog::merge` in `ca67b0cbab` to each authored layer before overlaying it on the collection defaults and preceding layers. Do not add a second converter or give aliases global priority. A child canonical value must still override an inherited legacy-renamed value. The flattened direct record remains the representation of the resolved `DynamicPrintConfig`, not the first place legacy keys are interpreted. Keep source identity and variant completion intact.

The stock Afinia and Tiertime process ancestors (`resources/profiles/Afinia/process/fdm_process_afinia_common.json:76` and `resources/profiles/Tiertime/process/fdm_process_tiertime_common.json:76`) contain `wall_infill_order=outer wall/inner wall/infill`. `src/libslic3r/PrintConfig.cpp:9857–9869` rewrites this to `wall_sequence=outer wall/inner wall`. On the feature plate, Native consequently prints the frame's first-layer outer contour before its hole; Ares defaults to `inner wall/outer wall` and prints the hole first. The G-code travels to the same two wall starts. The preceding support remains support, but both divergent travels are to object walls. Changing only the ancestor to the equivalent canonical spelling restores Ares's wall order without changing Native's output apart from the generator banner.

## Scope

Included: legacy normalization before overlay on the manifest-backed, inherited system process path. Preserve existing option wire forms, source admission, child precedence, and process variant completion. If the shared source-record path changes, retain machine and filament behavior with existing regression cases.

Deferred: new legacy conversion rules, changes to catalog include or installed/user preset resolution, wall collection ordering, seam placement, support ordering, avoid-crossing, retract/lift, progress reporting, and later stock G-code differences.

## Public verification

Add a CLI parity case in a child of `crates/ares-cli/tests/orca_parity/load_settings_3mf_inherits.rs`. Slice a synthetic cube through `--load-settings` with a manifest-backed process that inherits an uninstantiated base authoring only the legacy outer-first token. Compare Native and Ares's serialized `wall_sequence` and first emitted object wall role. In the inherited legacy case both must select outer-first; no private merge state is asserted.

Compare a modern outer-first parent, a legacy outer-first parent with an explicit modern inner-first child, and a direct non-inherited legacy outer-first process. These distinguish inheritance precedence from token conversion. Run both Native lanes and the applicable manifest identity, legacy overlay, and process variant-width cases. Leave stream comparators unchanged; the full stock feature streams have later differences outside this slice.
