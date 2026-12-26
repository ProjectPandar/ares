# CLI Direct-Import Selection of Non-Instantiable User and Root Presets

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Preset.cpp:1904-1905,2125`: User presets loaded from `--datadir` with `"instantiation": "false"` are committed into `PresetCollection::m_presets` with `is_visible = false`.
- `OrcaSlicer/src/libslic3r/PresetBundle.cpp:585-599`: `find_loaded` matches CLI `--load-settings` / `--load-filaments` files against loaded presets by canonical `preset.file` path without filtering on `is_visible`.
- `OrcaSlicer/src/OrcaSlicer.cpp:2121-2123`: Flattened preset files with no `inherits` key bypass the preset bundle lookup and apply their config directly regardless of `"instantiation"`.
- System vendor presets with `"instantiation": "false"` and a non-empty `inherits` chain are excluded from `PresetBundle` manifest instantiation and remain rejected as missing setting files (`CLI_FILE_NOTFOUND`).

## Ares Destination Boundary

- `crates/ares-core/src/profiles/catalog/store.rs`: In `Catalog::insert`, register admitted direct-import presets (`self.direct_imports == true`) in `self.selectable` even when `document.instantiation.as_deref() == Some("false")`. Vendor catalogs (`self.direct_imports == false`) keep non-instantiable templates excluded from `self.selectable` and manifest admission.

## Included and Deferred Behavior

- **Included:** Direct CLI `--load-settings` and `--load-filaments` selection of `"from": "User"` presets with `"instantiation": "false"` and root presets without `inherits`, while keeping inherited system `"instantiation": "false"` presets rejected.
- **Deferred:** UI visibility filtering of non-instantiable user presets (no UI runtime in `ares-core`).

## Compatibility Shell

`Catalog::direct_imports` models the per-invocation CLI preset composition table created after `admit_document` resolves file identity; allowing non-instantiable direct imports removes the divergence from `PresetBundle::find_loaded`.
