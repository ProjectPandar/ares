# Isolated CLI User and System Preset Bundles

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:2084-2135`: `ensure_cli_preset_bundle`,
  `ensure_system_preset_resolver`, and `resolve_preset`.
- `OrcaSlicer/src/libslic3r/PresetBundle.cpp:556-688`:
  `PresetBundle::resolve_preset_config` and `PresetBundle::load_source_vendor`.

## Behavior

When the CLI resolves `--load-settings` and `--load-filaments` files with
`inherits`, upstream keeps two independent `PresetBundle` instances:

1. `cli_preset_bundle` (`allow_source_manifest = false`): loaded once from
   `--datadir` (`system/` vendors + `user/<preset_folder>/` directories and
   bundles) for `"from": "User"` / `"user"` presets.
2. `system_preset_resolver` (`allow_source_manifest = true`): loads
   manifest-backed vendor trees on demand (keyed per `(root_dir, vendor_id)`)
   for `"from": "system"` presets.

Because the two bundles are isolated, a CLI invocation that mixes
`"from": "system"` files (from an installed/repo profile tree or
`--datadir/system`) with `"from": "User"` files (from `--datadir/user/...`) in
any order never inserts `OrcaFilamentLibrary` or shared vendor manifests twice
into the same selectable preset catalog.

## Ares Destination Boundary

- `crates/ares-core/src/profiles/catalog/source_records.rs`:
  `LoadedPresetSources::extend_loaded` absorbs resolved user records from an
  isolated user-bundle `LoadedPresetSources` without merging its vendor catalog
  into the system source-manifest catalog.
- `crates/ares-cli/src/preset_sources/user.rs`: `load_user_presets` loads
  `datadir/system` and user preset directories into a dedicated local
  `LoadedPresetSources` and transfers only its resolved `loaded` user records
  via `extend_loaded`.
- `crates/ares-cli/src/preset_sources/resolve.rs`: keeps system source-manifest
  resolution isolated from the user bundle.

## Included vs Deferred

- **Included:** Isolating the `--datadir` user-preset bundle from the system
  source-manifest catalog for mixed `--load-settings` and `--load-filaments`
  calls (both same-tree `--datadir/system` + `--datadir/user` and cross-tree
  external system + `--datadir/user`, in either argument order).
- **Deferred:** Separate per-`(root_dir, vendor_id)` caching when two
  `"from": "system"` files originate from two distinct filesystem roots
  containing the same vendor id (keep surgical unless triggered).
