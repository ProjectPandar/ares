# User and subscribed preset bundles

## Scope

Port datadir user preset bundle discovery, canonical bundle names, and parent
resolution for `--load-settings` inheritance. GUI bundle management,
`.ini` config bundles, and `.opc` preset caches are separate features.

## Upstream contract

- `Preset.hpp:31-46` defines `user`, `system`, `_local`, `_subscribed`,
  `bundle_metadata.json`, and the `process` / `filament` / `machine`
  collection directories.
- `PresetBundle.cpp:1411-1526` (`PresetBundle::load_user_presets`) loads
  `_local/<dir>` first, then `_subscribed/<dir>`, then the flat
  `process` / `filament` / `machine` directories. Only directories containing
  a readable, well-typed `bundle_metadata.json` are loaded; missing or invalid
  metadata skips the whole bundle.
- `PresetBundle.cpp:9219-9259` (`BundleMetadata::load_from_json`) reads the
  metadata JSON: every field is optional, but a present field must have its
  declared type.
- `PresetBundle.cpp:1390-1409` (`load_bundle_presets`) loads bundle collections
  in `process`, `filament`, `machine` order with an explicit bundle origin.
- `Preset.cpp:172-193` and `:1827-1837` compute canonical names:
  `_local/<id>/<bare>` or `_subscribed/<id>/<bare>` for a bundle id, and the
  bare file stem when the id is empty. The file stem, not the JSON `name`, is
  the collection key. Parent references use those canonical names.
- `Preset.cpp:2032-2126` (`PresetCollection::load_presets`) loads a `base`
  subdirectory before the files in its directory, keeping the bundle origin.
  It resolves each file against previously loaded collections, not against
  another file in the same pass.
- `Preset.cpp:1856-2027` (`resolve_user_preset`) requires a valid version and
  resolves `inherits` through the loaded collection. `.info` only populates
  cloud-sync bookkeeping (`sync_info`, `user_id`, `setting_id`, `base_id`,
  `updated_time`, `Preset.cpp:701-731`); it does not change the resolved
  configuration.
- `PresetBundle.cpp:556-652` (`resolve_preset_config`) admits a
  `--load-settings` source file by filesystem identity, not by filename or
  JSON display name.

## Ares changes

- `crates/ares-core/src/profiles/import.rs`: expose byte parsing for
  `bundle_metadata.json`, sharing the existing bundle metadata parser and
  validating present fields, including the optional preset-name lists.
- `crates/ares-cli/src/preset_sources.rs`: scan `_local` and `_subscribed`
  under the selected user folder before flat user directories, validate the
  metadata file, and pass the canonical `_local/<id>/` or `_subscribed/<id>/`
  prefix through directory and `base` loading into `add_user_directory`.
  `LoadedPresetSources` already keys user imports by collection name, resolves
  user-scope parent names against the catalog, and binds source identities.

## Deferred

- Bundle writing, metadata list bookkeeping, reload/export/list GUI APIs
  (`PresetBundle.cpp:1548-1660`, `reload_local_bundle`, `list_local_bundle_ids`,
  `BundleMetadata::save_to_json`) are not reachable from the CLI.
- `.info` cloud-sync fields are kept unparsed because they do not affect
  slicing configuration or CLI admission.
- `.ini` config bundle files and `.opc` vendor preset caches are tracked as
  separate chains/measurements.
