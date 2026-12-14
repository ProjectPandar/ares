# Unsliced `--export-3mf` for plain 3MF files carrying `Slic3r_PE` members

## Boundary and upstream behavior

This change ports one input shape of the unsliced `--export-3mf` route from
OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`): a plain 3MF
archive (root relationships, one model part, content types) with a single
mesh object and a single build item, an `Application PrusaSlicer-…` root
metadata tag, no `Metadata/project_settings.config` member, and one legacy
member, either `Metadata/Slic3r_PE.config` or
`Metadata/Slic3r_PE_model.config`.

Upstream, the first `.3mf` input is loaded through
`_BBS_3MF_Importer::_load_model_from_file`
(`src/libslic3r/Format/bbs_3mf.cpp:1794`). The legacy member names exist
only as commented-out constants (`bbs_3mf.cpp:227-228`) and their
print-config branches are commented out (`:2038-2041`); no live branch in
the archive-member loop (`:2030-2136`) matches either name, so both fall
into the final `else` (`:2132-2134`) and are skipped. Their contents never
become config or object metadata: the model-config member's object name,
extruder, and wall-loop entries do not reach the loaded model. The rest
of the load is the standard path — root tags set the bbl-family flag only
for bbl prefixes or a parseable `OrcaSlicer` tag (`:4171-4188`, so a
`PrusaSlicer` application leaves it false), no settings member means the
`:2042` branch is skipped and the empty config is completed from
`FullPrintConfig` defaults (`src/OrcaSlicer.cpp:4255-4256`), and the
export action stores the model with `Slic3r::store_bbs_3mf`
(`bbs_3mf.cpp:9723`).

Rust destination: `crates/ares-core/src/project/export/geometry/load.rs`
(the plain loader's archive-member admission). Everything downstream —
metadata capture, defaults completion, placement, and the package writer
— is the existing plain route for settings-absent inputs. The
saved-project route (input carries `model_settings.config`) is unchanged.

## Current Ares gap

The plain loader's archive-member check admits only the model part, the
relationships, the content types, and the consumed settings member; the
`Slic3r_PE` members refuse there before any geometry or metadata is read.
Both in-scope corpus inputs (`tests/parity/three-mf-geometry-import/
prusa-legacy-print-config.3mf` and `prusa-model-config.3mf`) are single
mesh objects/items with no transforms, no color groups, and no facet
properties, so member admission is the whole gap.

## Contract

Extend only the plain route, only for this shape:

1. `geometry::plain` admits `Metadata/Slic3r_PE.config` and
   `Metadata/Slic3r_PE_model.config` as skipped members. They are never
   read: no content becomes settings, object metadata, or anything else,
   matching the final-else skip (`bbs_3mf.cpp:2132-2134`). Every other
   non-plain member keeps refusing at the same site.
2. The admitted inputs then follow the existing settings-absent plain
   path unchanged: the `PrusaSlicer` application tag leaves the
   bbl-family flag false, settings come from the defaults completion,
   the single object takes the arrange outcome, and the loaded metadata
   reaches the writer.

## Included and deferred behavior

Included: the two legacy member names on single-mesh plain inputs —
2 corpus inputs.

Deferred, each with its upstream reason:

- Every other unnamed archive member: upstream skips them in the same
  final `else` (`bbs_3mf.cpp:2132-2134`), but admitting-and-ignoring
  arbitrary members is a broader decision than the two named legacy
  members whose branches are commented out (`:227-228`, `:2038-2041`).
  They keep refusing here.
- Root entries with other names: upstream stores every named entry in
  `metadata_items` (`bbs_3mf.cpp:4255-4258`) and the saved loader already
  captures all of them; the plain route admits only `Application` and
  `OrcaSlicer`. Kept refused here.
- No metadata and no settings member: defaults completion on an empty
  config (`src/OrcaSlicer.cpp:4255-4256`) is already handled for that
  shape; adding a legacy member to it changes only admission, not the
  settings source.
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

Public-API parity cases over both in-scope inputs: run both binaries with
the plain `--export-3mf` argv (no preset files, no transforms), then compare
the exported archives member by member in fixed order in both lanes
(official and seeded), reusing `compare_archive_members` as the embedded
settings cases do. Member-byte ordered compare is the comparator because
upstream zip timestamps are wall-clock.
