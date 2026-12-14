# Unsliced `--export-3mf` for plain 3MF files carrying `project_settings.config`

## Boundary and upstream behavior

This change ports one input shape of the unsliced `--export-3mf` route from
OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`): a plain 3MF
archive (root relationships, one model part, content types) that carries
`Metadata/project_settings.config` but no `Metadata/model_settings.config`,
with a single mesh object and a single build item.

Upstream, the first `.3mf` input is loaded with
`LoadModel|LoadConfig|AddDefaultInstances|LoadAuxiliary`
(`src/OrcaSlicer.cpp:1749`) through `Model::read_from_file`
(`src/libslic3r/Model.cpp:472`) into
`_BBS_3MF_Importer::_load_model_from_file`
(`src/libslic3r/Format/bbs_3mf.cpp:1794`). In that importer's archive loop,
`Metadata/project_settings.config` is read whenever config loading is enabled
(`bbs_3mf.cpp:2042-2044`) by `_extract_project_config_from_archive`
(`bbs_3mf.cpp:2791`), which hands the member to
`DynamicPrintConfig::load_from_json` (`bbs_3mf.cpp:2806`). Root `Application`
and `OrcaSlicer` metadata tags only set the bbl-family flag and file version
(`bbs_3mf.cpp:4167-4188`); they do not otherwise change the model.

For a bbl-family 3MF, the CLI then creates the
`upward_compatible_machine` option on the loaded config
(`src/OrcaSlicer.cpp:1894`,
`config.option<ConfigOptionStrings>("upward_compatible_machine", true)`),
so the exported `project_settings.config` carries that key (empty when the
input sets none) exactly for bbl-family inputs. An empty or sparse loaded
config is completed from `FullPrintConfig` defaults before the export action
(`src/OrcaSlicer.cpp:4255-4256`). The action calls
`CLI::export_project` (`src/OrcaSlicer.cpp:8081`, `:8377`), which stores the
model with `Slic3r::store_bbs_3mf` (`bbs_3mf.cpp:9723`); the project settings
member is written by `_add_project_config_file_to_archive`
(`bbs_3mf.cpp:8200-8207`).

Rust destination: `crates/ares-core/src/project/export/geometry/load.rs`
(the plain loader), the plain branch of
`crates/ares-core/src/project/export/saved_presets.rs`, and
`crates/ares-core/src/project/export/project_settings.rs` (settings
serialization), reusing the project-settings resolution in
`crates/ares-core/src/project/load/settings.rs`. The saved-project route
(input carries `model_settings.config`) is unchanged.

## Current Ares gap

`CliUnsliced3mf::admit`
(`crates/ares-core/src/project/export/saved_presets.rs:21-38`) selects the
saved route only when `model_settings.config` is present. Every input in
scope therefore reaches the plain route, which refuses it at three sites:

- the archive-member check in `geometry::plain`
  (`crates/ares-core/src/project/export/geometry/load.rs:54-59`) rejects
  `Metadata/project_settings.config` itself;
- the advanced-metadata condition (`load.rs:89-104`) rejects the root
  `Application`/`OrcaSlicer` tag entries;
- the plain branch takes its settings only from CLI-supplied flattened
  presets (`saved_presets.rs:110-111`,
  `project_settings.rs:127-135`), never from the embedded member.

All 17 in-scope corpus inputs (under
`tests/parity/three-mf-geometry-import/`: payloads `{}`, a known
`layer_height` key, and one unrecognized key) are single mesh
objects/items with no transforms, no color groups, and no facet properties,
so geometry already parses — admission and settings sourcing are the whole
gap.

## Contract

Extend only the plain route, only for this shape:

1. `geometry::plain` admits `Metadata/project_settings.config` as a consumed
   member and parses it with the existing embedded-JSON reader
   (`ProjectSettingsRaw::from_embedded_json`). Every other non-plain member
   keeps refusing at the same site. An unparseable member keeps refusing.
2. The advanced-metadata condition admits root entries named `Application`
   or `OrcaSlicer` (the only names in scope) and hands them to the package
   writer as loaded metadata: the writer overwrites `Application` and the
   design slots and preserves the remaining entries at their sorted
   positions, matching the upstream writer's handling of the loaded
   metadata map. All other
   conditions in that check (required extensions, color groups, `pid`,
   object type, build-item printable/path, facet paint/face properties)
   keep refusing.
3. The plain branch returns the embedded raw settings and the bbl-family
   flag (the existing predicate over root metadata,
   `crates/ares-core/src/project/load.rs:197-204`) alongside the object.
4. Settings for this branch come from the embedded raw: normalize it as the
   project load does, materialize it with the existing resolution
   (`load/settings.rs`, the `FullPrintConfig` completion counterpart of
   `src/OrcaSlicer.cpp:4255-4256`), apply CLI overrides through that same
   materialization, then insert the typed defaults the sparse form lacks:
   the flush-volumes matrix from the resolved typed settings when absent,
   the preset-group columns sized by the loaded filament count + 2 (the
   `filament_settings_id` entries in the embedded member, absent = 0;
   upstream `filament_count` at `src/OrcaSlicer.cpp:1893` and the column
   resize at `:3204-3205`), and
   `upward_compatible_machine` from the resolved typed settings when the
   input is bbl-family (`src/OrcaSlicer.cpp:1894`, with
   `print_compatible_printers` created on the next line `:1895` and
   completed from defaults for every input). The resolved typed
   settings must be single-nozzle FFF, checked with the existing
   single-nozzle rule applied to the typed values. Serialization stays in
   `write_raw`, so unknown keys in the embedded member are dropped exactly
   as the option-definition loop drops them.
5. Inputs without the member keep the existing CLI-preset settings path
   unchanged, including its completeness requirement.
6. Placement follows the upstream arrange flag: `need_arrange` starts true
   (`src/OrcaSlicer.cpp:1545`) and a bbl-family first file clears it
   (`:1768`). A bbl-family input therefore keeps its build-item placement
   (volume-offset transfer only; no bed grounding). A non-bbl input in
   scope takes the single-object arrange outcome instead: the instance is
   grounded to the bed and its footprint is centered on the plate from the
   resolved printable area, and the exported model settings carry the
   plate instance record. Multi-object arranging stays out of scope.

## Included and deferred behavior

Included: parseable embedded settings (empty, known keys, unrecognized
keys), tag-only root metadata, single mesh object/item — 17 corpus inputs.

Deferred, each with its upstream reason:

- Malformed embedded settings JSON: upstream records the
  `load_from_json` failure and continues with the config as loaded
  (`bbs_3mf.cpp:2807-2810`); the Ares embedded reader fails hard
  (`crates/ares-core/src/project/load.rs:316-319`). Kept refused here.
- No embedded settings member: upstream completes an empty config from
  defaults (`src/OrcaSlicer.cpp:4255-4256` after the `:2042` branch is
  skipped). That defaults-only sourcing is a separate slice; the
  completeness requirement stays.
- `Metadata/Slic3r_PE.config` / `Slic3r_PE_model.config` members: no live
  importer branch consumes them in v2.5.0 (`bbs_3mf.cpp:2132-2134` skip;
  the print-config branches are commented out at `:2038-2041`), so their
  contents never become config. Ignoring unknown members is a different
  change from consuming a named one.
- Multiple objects, components objects, and transformed multi-item builds:
  upstream assembly and the other-vendor instance split
  (`bbs_3mf.cpp:2140-2185`) are not part of the plain loader.
- `model_settings.config` without `project_settings.config`: upstream
  parses model settings unconditionally (`bbs_3mf.cpp:2087-2095`) and
  applies object/part metadata at assembly (`bbs_3mf.cpp:2298-2316`). The
  Ares saved admission instead stops at the missing-settings upward check
  (`crates/ares-core/src/project/load.rs:207-211`). Separate slice.
- Empty `<build/>`: upstream throws before default instances are added
  (`src/libslic3r/Model.cpp:500-501`). The plain loader's one-item guard
  keeps refusing; that parity state is unchanged.

## Verification

Public-API parity cases over all 17 in-scope inputs: run both binaries with
the plain `--export-3mf` argv (no preset files, no transforms), then compare
the exported archives member by member in fixed order in both lanes
(official and seeded). Member-byte ordered compare is the comparator because
upstream zip timestamps are wall-clock; the comparison helper already used
by the unsliced-export cases (`compare_archive_members`) is reused.
