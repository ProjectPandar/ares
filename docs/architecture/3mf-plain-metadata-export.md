# Unsliced `--export-3mf` for plain 3MF files with root metadata and no settings member

## Boundary and upstream behavior

This change ports one input shape of the unsliced `--export-3mf` route from
OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`): a plain 3MF
archive (root relationships, one model part, content types) with a single
mesh object and a single build item, root `Application`/`OrcaSlicer`
metadata tags, and no `Metadata/project_settings.config` member.

Upstream, the first `.3mf` input is loaded with
`LoadModel|LoadConfig|AddDefaultInstances|LoadAuxiliary`
(`src/OrcaSlicer.cpp:1749`) through `Model::read_from_file`
(`src/libslic3r/Model.cpp:472`) into
`_BBS_3MF_Importer::_load_model_from_file`
(`src/libslic3r/Format/bbs_3mf.cpp:1794`). Root metadata is handled per tag
kind in `_handle_end_metadata` (`bbs_3mf.cpp:4162-4260`):

- `Application` (`BBL_APPLICATION_TAG`, `bbs_3mf.cpp:197`, handled at
  `:4171-4181`): a value starting `BambuStudio-` or `OrcaSlicer-` sets
  `m_is_bbl_3mf` and parses the generator version; any other value (for
  example `PrusaSlicer-…`) sets neither.
- `OrcaSlicer` (`ORCASLICER_TAG`, `bbs_3mf.cpp:199`, handled at
  `:4182-4188`): a parseable semver value sets `m_is_bbl_3mf` on its own;
  the `Application` value does not need to be a bbl prefix for this.
- Every named entry is then stored in `model_info.metadata_items`
  (`bbs_3mf.cpp:4255-4258`), which the exporter seeds its output metadata
  map from (`bbs_3mf.cpp:7236-7240`): `Application` is overwritten there
  (`:7276`) with a fresh `OrcaSlicer` line after it (`:7306-7314`), while a
  loaded `OrcaSlicer` entry survives at its sorted position.

With no project-settings member, the `:2042` branch is never taken and the
loaded config stays empty. It is completed from `FullPrintConfig` defaults
both ways (`src/OrcaSlicer.cpp:4255-4256`, with `printer_technology`
forced at `:4246`) before the export action `CLI::export_project`
(`src/OrcaSlicer.cpp:8081`, `:8377`) stores the model with
`Slic3r::store_bbs_3mf` (`bbs_3mf.cpp:9723`). Two bbl-family consequences
follow from the same flag: `need_arrange` starts true
(`src/OrcaSlicer.cpp:1545`) and a bbl-family first file clears it
(`:1768`), and the loaded config gains the empty
`upward_compatible_machine` option (`:1894`) that the exported flat
settings then carry.

Rust destination: `crates/ares-core/src/project/export/geometry/load.rs`
(the plain loader), the plain branch of
`crates/ares-core/src/project/export/saved_presets.rs`, and
`crates/ares-core/src/project/export/project_settings.rs` (settings
serialization), reusing the project-settings resolution in
`crates/ares-core/src/project/load/settings.rs` and the root-metadata
predicate `is_bbl_family_metadata`
(`crates/ares-core/src/project/load.rs:308-314`). The saved-project route
(input carries `model_settings.config`) is unchanged.

## Current Ares gap

On the plain project-settings base, `geometry::plain` already admits root
entries named `Application` or `OrcaSlicer`, but it captures the
bbl-family flag and the loaded metadata only when a
`Metadata/project_settings.config` member is present. With the member
absent the plain branch drops both: the instance is grounded as if
non-bbl, no loaded metadata reaches the writer, and the settings come only
from CLI-supplied flattened presets, whose completeness requirement
(`crates/ares-core/src/project/export/project_settings.rs:127-135`)
refuses the no-preset export.

All 6 in-scope corpus inputs (under
`tests/parity/three-mf-geometry-import/`, the `*-absent.3mf` variants) are
single mesh objects/items with no transforms, no color groups, and no
facet properties, so geometry already parses — metadata capture and
settings sourcing are the whole gap. Their tag values cover every branch
above: `Application` = `BambuStudio-2.3.2` / `BambuStudio-2.4.0` /
`OrcaSlicer-2.2.0` (bbl prefix), `PrusaSlicer-2.9.0` (no bbl flag), and
`OrcaSlicer` tags `2.3.2` / `2.5.0-beta` beside a bbl `Application`.

## Contract

Extend only the plain route, only for this shape:

1. `geometry::plain` returns the bbl-family flag and the loaded root
   metadata alongside the object whenever a settings member is present or
   root metadata entries exist; the embedded settings become optional in
   that return. The saved loader already captures every root entry into
   `model_info` (`crates/ares-core/src/project/load/graph.rs:34-58`, the
   `metadata_items` tail above); the plain route keeps admitting only the
   two tag names in scope, which is all the in-scope inputs carry.
2. The advanced-metadata condition is otherwise unchanged: required
   extensions, color groups, `pid`, object type, build-item
   printable/path, and facet paint/face properties keep refusing, as do
   root entries with any other name.
3. Settings for the settings-absent branch come from an empty raw config
   through the same path the embedded branch uses: the existing
   resolution/materialization (the `FullPrintConfig` completion
   counterpart of `src/OrcaSlicer.cpp:4255-4256`, with CLI overrides
   applied there), the same typed single-nozzle FFF check, and the same
   insertions — flush-volumes matrix and `print_compatible_printers` from
   the resolved typed settings when absent, preset-group columns sized by
   the loaded filament count (absent here, so 0 + 2), and
   `upward_compatible_machine` exactly when the captured bbl-family flag
   is set (`src/OrcaSlicer.cpp:1894`). Serialization stays in `write_raw`.
   This defaults sourcing applies only when no CLI preset files were
   supplied; a supplied preset selection keeps the existing CLI-preset
   path unchanged, including its completeness requirement.
4. Placement follows the captured flag, as in the embedded branch:
   bbl-family keeps its build-item placement (volume-offset transfer
   only, no bed grounding); a non-bbl input takes the single-object
   arrange outcome (grounded, footprint centered on the resolved plate,
   plate instance record in the exported model settings).
5. The loaded metadata reaches the package writer, which regenerates
   `Application` and the design slots and preserves the remaining loaded
   entries at their sorted positions (the exporter's seeded map,
   `bbs_3mf.cpp:7236-7314`).

## Included and deferred behavior

Included: settings-absent plain inputs whose only root metadata is
`Application` and/or `OrcaSlicer`, single mesh object/item — 6 corpus
inputs.

Deferred, each with its upstream reason:

- No metadata and no settings member: upstream reaches the same defaults
  completion (`src/OrcaSlicer.cpp:4255-4256` after the `:2042` branch is
  skipped) but there is no tag to read, so the trigger is the absent
  member alone rather than captured metadata. Separate slice.
- `Metadata/Slic3r_PE.config` / `Slic3r_PE_model.config` members: no live
  importer branch consumes them in v2.5.0 (`bbs_3mf.cpp:2132-2134` skip;
  the constants are commented out at `:227-228`), so their contents never
  become config. Admitting-and-ignoring named members is a different
  change from consuming metadata.
- Root entries with other names: upstream stores every named entry in
  `metadata_items` (`bbs_3mf.cpp:4255-4258`) and the saved loader already
  captures all of them; the plain route admits only `Application` and
  `OrcaSlicer` here. The design-slot tags (`Title`, `Origin`, …) belong
  to the saved loader's handling, not this plain shape.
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

Public-API parity cases over all 6 in-scope inputs: run both binaries with
the plain `--export-3mf` argv (no preset files, no transforms), then compare
the exported archives member by member in fixed order in both lanes
(official and seeded), reusing `compare_archive_members` as the embedded
settings cases do. Member-byte ordered compare is the comparator because
upstream zip timestamps are wall-clock.
