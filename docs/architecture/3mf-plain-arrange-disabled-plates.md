# Plain `--export-3mf` with `--arrange 0`: empty plate instance list

## Boundary and upstream behavior

With the CLI `--arrange 0` mode, `need_arrange` is cleared
(`OrcaSlicer.cpp:5052-5059`, the `:5619` arrange block is skipped), so
`rebuild_plates_after_arrangement` (`OrcaSlicer.cpp:6091-6093`) never
runs on this route. That rebuild is what repopulates each plate's
`obj_to_instance_set` (`PartPlate.cpp:8389` `reload_all_objects` inside
`rebuild_plates_after_arrangement` at `:8374`), and
`store_to_3mf_structure` (`PartPlate.cpp:8422`) fills the exporter's
`objects_and_instances` from that set (`:8450-8455`). With arrange off
the set stays empty, so the writer (`bbs_3mf.cpp:8575-8617`) emits the
plate record with metadata only and no `<model_instance>` entries,
while object records and build-item transforms are written normally.

Rust destination: the plain branch of
`crates/ares-core/src/project/export/saved_presets.rs`, whose
`SavedPlate::plain` records currently follow only the `arranged`
defaults/bbl computation and ignore the arrange-disabled mode already
plumbed through the arrange tuple (slice-a, `3636108f33`).

## Current Ares gap

With `--arrange 0` and no preset files, Ares writes plate
`model_instance` records (object/instance/identify ids) where Native
writes none. Build-item transforms already match (the arrange-enabled
condition from slice-a); only `Metadata/model_settings.config` plate
instances differ (manual witness at `3636108f33`:
`manual-multi-arrange0-*` in the slice-a evidence).

## Contract

1. On the plain route, plate instance records are written only when
   the arrange outcome was taken (arrange enabled and non-bbl), the
   same condition that gates the arrange path in `geometry::load`.
2. With `--arrange 0` the exported plate record carries its metadata
   and no instances; every other member is unchanged.

## Included and deferred behavior

Included: plain multi-object input under `--arrange 0` (both lanes).
Deferred: saved-route plate records under `--arrange 0` (loaded
model-settings plates follow a different upstream population path),
and bbl-family plain plates (already instance-free on this route).

## Verification

Public-API parity case over `tests/parity/export-stl-plain-raw/multi.3mf`
with `--arrange 0 --export-3mf`: live Native comparison in both lanes,
whole archive, with the plain multi-mesh accommodations (split-object
member block sorted by name, model-settings object records unordered).
