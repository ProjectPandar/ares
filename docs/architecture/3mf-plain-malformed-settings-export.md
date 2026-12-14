# Unsliced `--export-3mf` continuing past a malformed `project_settings.config` on the plain route

## Boundary and upstream behavior

This change ports one failure path of the unsliced `--export-3mf` route from
OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`): a plain 3MF
archive carrying a `Metadata/project_settings.config` member whose JSON
does not parse, with a single mesh object and a single build item.

Upstream, `_BBS_3MF_Importer::_extract_project_config_from_archive`
(`src/libslic3r/Format/bbs_3mf.cpp:2791`) hands the extracted member to
`DynamicPrintConfig::load_from_json` (`bbs_3mf.cpp:2806`). On failure it
records the error and returns (`bbs_3mf.cpp:2807-2810`,
`add_error("Error load config from json:" + reason); return;`); the caller
in the archive loop ignores the outcome (`:2042-2044`) and loading
continues with the config as it stands — the failed load contributed no
keys, so the config is completed from `FullPrintConfig` defaults before
export (`src/OrcaSlicer.cpp:4255-4256`), exactly as an empty member would
be. Measured on the pinned Native binary in both lanes: exit 0, no
stdout/stderr output, and member-identical exports for the two corpus
inputs below; the recorded error has no observable surface on this route
(no message, no exit-code change).

Rust destination: `crates/ares-core/src/project/export/geometry/load.rs`
(the plain loader's embedded-settings parse). The saved-project loader's
hard failure on the same member is a different route and is unchanged.

## Current Ares gap

`geometry::plain` parses the member with
`ProjectSettingsRaw::from_embedded_json` and maps any error to a hard
invalid-input error, refusing the export. Both in-scope corpus inputs
(`tests/parity/three-mf-geometry-import/bambu-malformed-project-config.3mf`
and `malformed-project-config.3mf`, payload `{`, single mesh object/item)
therefore refuse where Native exports with defaults.

## Contract

Extend only the plain route, only for this failure:

1. When the embedded-settings parse fails on the plain route, the loader
   records the failure the way the upstream extraction does — the parse
   is abandoned and loading continues with the config as it stands. On
   this route the config before the failed load is empty, so the plain
   branch then completes it from defaults through the existing embedded
   path (materialization with CLI overrides, typed single-nozzle FFF
   check, flush matrix / preset-group / `print_compatible_printers`
   inserts, and `upward_compatible_machine` exactly for a bbl-family
   input, as already implemented for parseable members). No error is
   surfaced by this route: Native's recorded error is likewise not
   observable in exit code or output on the export route, and Ares has no
   error-list surface here to record it into.
2. A parseable member is unchanged. The saved loader keeps failing hard
   on the same payload; this tolerance is scoped to the plain loader's
   parse site.

## Included and deferred behavior

Included: unparseable embedded settings JSON on single-object plain
inputs — 2 corpus inputs (one bbl-tagged, one untagged).

Deferred, each with its upstream reason:

- Partially parseable members that upstream's `load_from_json` accepts
  with substitutions: different upstream outcome at the same line
  (`bbs_3mf.cpp:2806` success path); the Ares embedded reader's
  accept/refuse boundary is unchanged for parseable input.
- Multiple objects, components objects, and transformed multi-item builds:
  upstream assembly and the other-vendor instance split
  (`bbs_3mf.cpp:2140-2185`) are not part of the plain loader. Kept
  refused.
- `model_settings.config` without `project_settings.config`: upstream
  parses model settings unconditionally (`bbs_3mf.cpp:2087-2095`) and
  applies object/part metadata at assembly (`bbs_3mf.cpp:2298-2316`). The
  Ares saved admission instead stops at the missing-settings upward check
  (`crates/ares-core/src/project/load.rs:205-211`). Separate slice.
- Empty `<build/>` and ill-formed model XML: Native refuses both
  (`src/libslic3r/Model.cpp:500-501` empty throw; `:495` load-failed
  throw). The plain loader's guards keep refusing; unchanged.

## Verification

Public-API parity cases over both in-scope inputs: run both binaries with
the plain `--export-3mf` argv (no preset files, no transforms), then compare
the exported archives member by member in fixed order in both lanes
(official and seeded), reusing `compare_archive_members` as the embedded
settings cases do. Member-byte ordered compare is the comparator because
upstream zip timestamps are wall-clock; the two Native lane outputs are
also member-identical to each other for these inputs.
