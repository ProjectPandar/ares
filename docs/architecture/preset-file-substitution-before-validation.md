# Preset File Forward-Compatibility Substitutions

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Config.cpp:672-709` (`ConfigBase::set_deserialize_raw`): with the CLI's `ForwardCompatibilitySubstitutionRule::Enable` (`OrcaSlicer.cpp:1380`), failed scalar `coBool`, `coEnum`, and enum-vector deserialization substitutes the option default (or the bool truthiness verdict) and records a substitution.
- `OrcaSlicer/src/libslic3r/Config.hpp:2016-2043` (`ConfigOptionBoolsTempl::deserialize_with_substitutions`): unknown enum-like boolean-vector tokens substitute per element instead of failing.
- `OrcaSlicer/src/libslic3r/Preset.cpp:1883-1898` (`PresetCollection::resolve_user_preset`): user preset files use the same substitution-enabled loader; substituted presets remain loadable and are not discarded.

## Rust Destination Boundary
- `crates/ares-core/src/profiles/catalog/source_records.rs` (`LoadedPresetSources::add_user_directory`): run the shared preset JSON reader (including `normalize_unknown_wire_substitutions`) before option validation, so invalid scalar/vector booleans and enums are substituted rather than skipping the file.
- `crates/ares-core/src/profiles/load_settings/sanitize.rs`: shared scalar/boolean/enum substitution pass used by both direct `--load-settings`/`--load-filaments` files and `--datadir/user` preset discovery.

## Included and Deferred Behavior
- **Included:** Invalid scalar booleans, boolean vectors, scalar enums, and enum vectors in process, filament, and machine user presets substitute with the official warnings/defaults and remain selected.
- **Deferred:** Non-nullable numeric `nil` direct-load handling remains with the separate sanitize-before-resolve slice.
