# Saved 3MF export without `Metadata/project_settings.config`

## Boundary and upstream behavior

This slice covers the unsaved-project export route for 3MF archives that
carry `Metadata/model_settings.config` but omit
`Metadata/project_settings.config`. It follows OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

The importer treats the project-settings member as optional:
`bbs_3mf.cpp:2042-2044` reads it only when present, and
`bbs_3mf.cpp:2806-2810` records a parse failure without aborting the
load. The loaded raw config is then completed from defaults downstream
(`OrcaSlicer.cpp:4255-4256`). Root metadata still selects the BBL-family
branch (`bbs_3mf.cpp:4160-4187`), independently of version admission.
The model-settings member is detected separately by the saved-project
route (`saved_presets.rs::admit`, matching the archive entry
`Metadata/model_settings.config`), so a model-settings-only archive is a
saved project with an empty/default project-settings layer until defaults
are applied.

Rust destinations:
- `crates/ares-core/src/project/load.rs`: embedded settings reader and
  upward-machine-source capture.
- `crates/ares-core/src/profiles/load_settings/project.rs`: saved export
  fallback that consumes embedded raw settings.
- `crates/ares-core/src/project/export/saved_presets.rs`: saved-route
  detection and dispatch.

## Current Ares gap

When a saved project has a BBL-family root and `capture_cli_metadata` is
active, `load_project_from_archive` currently rejects a missing
`Metadata/project_settings.config` member with
`invalid project archive: entry "Metadata/project_settings.config" is missing`.
Even after admitting that member, the saved-export fallback in
`profiles/load_settings/project.rs::read_embedded_config` opens and
requires the same entry, so the missing member would fail again. The
saved STL route has a separate loader path and already exercises the
same fixture; this gap is specific to the saved 3MF export path.

## Contract

1. A saved 3MF archive containing `Metadata/model_settings.config` and
   omitting `Metadata/project_settings.config` is admitted by the saved
   export route for both normal and `--repair` invocations. The raw
   embedded settings are empty and completed from the existing defaults
   downstream.
2. The BBL-family metadata branch no longer requires the optional
   settings member; when the member is absent, upward-machine-source
   capture returns no source rather than an archive error. Non-BBL roots
   and non-saved plain 3MF inputs keep their current behavior.
3. There is one shared optional embedded-settings reader:
   `project::load::read_embedded_project_settings` delegates to the same
   `read_project_settings` path used by the full project loader. Missing
   and malformed members both continue with the empty raw config; no
   second default/parser path is added in the profile layer.
4. The existing 3MF writer generates the exported
   `Metadata/project_settings.config` and model members through the
   normal default-completion path. Archive-member comparison must match
   the reference output member names and content, with the existing
   parallel object-model comparison retained.
5. `Metadata/model_settings.config` presence remains the saved-route
   selector. Saved STL loading, route selection for other archive kinds,
   and unrelated member handling remain unchanged.

## Deferred behavior

- Missing-member handling for other optional archive members is not
  widened by this slice.
- Order-only differences in `Metadata/model_settings.config` object
  records among neighboring archives remain handled by the existing
  comparator and are not changed here.
- Slicing behavior and saved-route preview assets are outside this
  boundary.

## Verification

Run the saved `--export-3mf` route in both comparison lanes for
`bambu-model-config.3mf` with normal and `--repair` invocations. Keep the
existing malformed project-settings controls and saved STL fixture
controls as unchanged checks, and confirm the exported archive's
generated project-settings member matches the reference output.
