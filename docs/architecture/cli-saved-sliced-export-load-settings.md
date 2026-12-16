# Explicit settings in positional saved sliced 3MF export

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
loads `--load-settings` by preset kind in `src/OrcaSlicer.cpp:2279–2352`.
The explicit machine stages its own identity and config (`:2289–2327`).
An active `--uptodate-settings` list can stage retained presets of other
kinds, but does not displace an explicit replacement (`:2539–2617`).
`refresh_unlisted` reads the saved dirty columns before they are rewritten
(`:2775–2779`). `load_project_preset` only handles kinds with neither a
replacement nor a staged refresh config (`:3167–3200`). The printer merge
sizes the bookkeeping groups, clears the machine dirty/inherits entries
for a system replacement, and copies its config (`:3202–3231,3256`).
`Preset::load_external_config` (`src/libslic3r/Preset.cpp:1090–1118`)
defines the retained catalog merge. The effective config feeds validation,
slicing and the sliced archive (`OrcaSlicer.cpp:4277–4283,8081–8086,8393–8405`).

## Ares boundary

In `crates/ares-cli/src/export_3mf.rs`, remove the unconditional
`--load-settings` rejection for the existing saved sliced path. Put saved
sliced dispatch and preset loading coordination in `export_3mf/saved.rs`.
Use the existing `LoadSettingsRequest` and the saved-project replacement
composition (`profiles::compose_project_load_settings` and
`Project::from_3mf_with_profiles` in `ares-core`), with its retained refresh
and explicit-per-kind precedence. Feed the composed project into the
existing `CliSavedSlicedProject` / `ProjectSource` archive-capture path, so
validation, the report, G-code and exported settings all see the same
project. Do not reload the project or patch the archive after slicing.

Use the common preset parser and admission rules; do not discriminate by
preset name, source or number of argv entries. The parity claim is for the
measured flat same-name system machine on a saved single-plate BBL project,
with or without active process refresh. It does not establish parity for
machine-switch layout, inherited presets, or process replacement, but does
not add CLI gates for them. Saved sliced `--load-filaments` uses the same
replacement composition for slice 1: explicit filament files replace their
slots while omitted slots retain embedded presets, and combined settings and
filament replacements follow the same precedence. When `--outputdir` is
present, the admitted single saved plate publishes the loose G-code and
archive through the saved sliced export path. Other plate selectors, forced
arrangement and conversion remain on their existing routes or rejections;
they require other plate or geometry handling and do not enter this
composition path. Unsliced and STL routes remain unchanged.

## Verification

Use the pinned Native X1 Carbon cube with saved rod clearance `33` and
walls `2`. Require `46` with the explicit machine file, even when an active
refresh list supplies `45` for the same machine; active process refresh
raises walls to `3`. The inactive list does not change walls. A saved
machine dirty entry survives omission but clears on its system replacement.
The authored input can also activate refresh for other kinds; compare all
output rather than assuming the column is the only delta.

Run Native first in both official and seeded lanes on the committed tests
before implementation. Expect the five explicit replacement cases to fail
on Ares exit `254` and the omission, process-only and authored omission
controls to pass. On the fix, compare the whole sliced archive with its
existing checksum-aware comparator and the full report with only elapsed
fields normalized. Assert the machine and process values in both archive
settings and G-code and the wall count in the report.
