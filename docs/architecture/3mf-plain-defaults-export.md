# Unsliced `--export-3mf` for plain 3MF files with no metadata and no settings member

## Boundary and upstream behavior

This change ports one input shape of the unsliced `--export-3mf` route from
OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`): a plain 3MF
archive (root relationships, one model part, content types) with a single
mesh object and a single build item, no root metadata entries, and no
`Metadata/project_settings.config` member.

Upstream, the first `.3mf` input is loaded with
`LoadModel|LoadConfig|AddDefaultInstances|LoadAuxiliary`
(`src/OrcaSlicer.cpp:1749`) through `Model::read_from_file`
(`src/libslic3r/Model.cpp:472`) into
`_BBS_3MF_Importer::_load_model_from_file`
(`src/libslic3r/Format/bbs_3mf.cpp:1794`). With no project-settings member
the `:2042` branch is never taken, so the loaded config stays empty; with
no root metadata entries nothing sets `m_is_bbl_3mf`
(`_handle_end_metadata`, `bbs_3mf.cpp:4162-4260`). The CLI merges the
loaded config over its own (`src/OrcaSlicer.cpp:1993-1996`) and then
completes it from `FullPrintConfig` defaults both ways (`:4255-4256`, with
`printer_technology` forced at `:4246`); no preset files are required for
the export route to have a complete config. Because `is_bbl_3mf` is false,
the bbl block at `:1759` is skipped: `need_arrange` stays true (start
`:1545`, cleared only at `:1768`) and the
`upward_compatible_machine` option is never created (`:1894`), so the
exported flat settings carry 737 keys and the single object takes the
arrange outcome. The export action calls `CLI::export_project`
(`src/OrcaSlicer.cpp:8081`, `:8377`), which stores the model with
`Slic3r::store_bbs_3mf` (`bbs_3mf.cpp:9723`); the project settings member
is written by `_add_project_config_file_to_archive`
(`bbs_3mf.cpp:8200-8207`).

Rust destination: the plain branch of
`crates/ares-core/src/project/export/saved_presets.rs` and the embedded
settings writer in
`crates/ares-core/src/project/export/project_settings/embedded.rs`,
reusing the project-settings resolution in
`crates/ares-core/src/project/load/settings.rs` (the `FullPrintConfig`
completion counterpart). The saved-project route (input carries
`model_settings.config`) is unchanged.

## Current Ares gap

`geometry::plain` already loads these inputs (single mesh object/item, no
metadata, plain members), but the plain branch then takes its settings
only from CLI-supplied flattened presets
(`crates/ares-core/src/project/export/project_settings.rs`, the
completeness requirement), which refuses the no-preset export. The
settings-absent defaults path added for metadata-carrying inputs does not
reach them because their plain load returns no embedded record at all.

All 4 in-scope corpus inputs (`tests/parity/export-stl-plain-raw/plain.3mf`,
`altstem.3mf`, `noname.3mf`, and
`tests/parity/three-mf-geometry-import/other-absent.3mf`) are single mesh
objects/items with no transforms, no color groups, and no facet
properties, so settings sourcing and placement are the whole gap.

## Contract

Extend only the plain route, only for this shape:

1. When a plain `.3mf` load yields no embedded record (no settings member
   and no root metadata) and no CLI preset files were supplied, the plain
   branch completes an empty raw config through the same embedded path
   the metadata-carrying branch uses: the existing
   resolution/materialization (the `FullPrintConfig` completion
   counterpart of `src/OrcaSlicer.cpp:4255-4256`, with CLI overrides
   applied there), the same typed single-nozzle FFF check, and the same
   insertions — flush-volumes matrix and `print_compatible_printers` from
   the resolved typed settings when absent, and preset-group columns
   sized by the loaded filament count (absent here, so 0 + 2). No
   `upward_compatible_machine` key is inserted: with no metadata the
   bbl-family flag is false, matching the skipped `:1894` creation.
   Serialization stays in `write_raw`; no new default table is added.
2. Placement follows the non-bbl outcome: the instance is grounded to the
   bed and its footprint centered on the resolved plate (the existing
   single-object arrange outcome), and the exported model settings carry
   the plate instance record.
3. A supplied preset selection keeps the existing CLI-preset path
   unchanged, including its completeness requirement, and STL inputs keep
   that path as well: the defaults sourcing is scoped to plain `.3mf`
   inputs with no preset files.

## Included and deferred behavior

Included: metadata-less, settings-less plain inputs, single mesh
object/item — 4 corpus inputs.

Deferred, each with its upstream reason:

- `Metadata/Slic3r_PE.config` / `Slic3r_PE_model.config` members: no live
  importer branch consumes them in v2.5.0 (`bbs_3mf.cpp:2132-2134` skip;
  the constants are commented out at `:227-228`), so their contents never
  become config. Admitting-and-ignoring named members is a different
  change from sourcing defaults.
- Root entries with other names: upstream stores every named entry in
  `metadata_items` (`bbs_3mf.cpp:4255-4258`) and the saved loader already
  captures all of them; the plain route admits only `Application` and
  `OrcaSlicer`. Kept refused here.
- Malformed embedded settings JSON: upstream records the
  `load_from_json` failure and continues (`bbs_3mf.cpp:2807-2810`); the
  Ares embedded reader fails hard. Kept refused, as before.
- Multiple objects, components objects, and transformed multi-item builds:
  upstream assembly and the other-vendor instance split
  (`bbs_3mf.cpp:2140-2185`) are not part of the plain loader. Kept
  refused.
- `model_settings.config` without `project_settings.config`: upstream
  parses model settings unconditionally (`bbs_3mf.cpp:2087-2095`) and
  applies object/part metadata at assembly (`bbs_3mf.cpp:2298-2316`). The
  Ares saved admission instead stops at the missing-settings upward check
  (`crates/ares-core/src/project/load.rs:205-211`). Separate slice.
- Empty `<build/>`: upstream throws before default instances are added
  (`src/libslic3r/Model.cpp:500-501`). The plain loader's one-item guard
  keeps refusing; that parity state is unchanged.

## Verification

Public-API parity cases over all 4 in-scope inputs: run both binaries with
the plain `--export-3mf` argv (no preset files, no transforms), then compare
the exported archives member by member in fixed order in both lanes
(official and seeded), reusing `compare_archive_members` as the embedded
settings cases do. Member-byte ordered compare is the comparator because
upstream zip timestamps are wall-clock.
