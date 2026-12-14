# Unsliced 3MF export drops members its writer never produces

## Native boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), the
headless CLI export of a saved project without slicing
(`--export-3mf OUT INPUT`) loads the first 3MF through
`_BBS_3MF_Importer` (`src/libslic3r/Format/bbs_3mf.cpp:1482`) and
re-exports it through `CLI::export_project`
(`src/OrcaSlicer.cpp:8081`, `:8377-8405`) into
`Slic3r::store_bbs_3mf` (`bbs_3mf.cpp:9723`).

The importer dispatches only on members it knows (model and split
files, project/model settings, slice info, filament sequence, layer
heights, layer config ranges, brim ear points, custom G-code, cut
information, embedded presets, CAD recipe, textures, plate thumbnails
and G-code files, and the `Auxiliaries/` directory). Every other
member falls into the final else of the dispatch loop and is logged
and skipped (`bbs_3mf.cpp:2133`); it never reaches the model and
cannot affect the export. Plate G-code members (`Metadata/*.gcode`,
`:2120-2121`) are extracted to the backup directory by the scanner,
but the exporter writes G-code only from sliced plate data
(`_add_gcode_file_to_archive`, `bbs_3mf.cpp:9005-9026`, called at
`:6825` when plate data carries G-code) and writes the
`Metadata/_rels/model_settings.config.rels` relationship only
alongside those G-code members (`:8615`). An unsliced export
therefore never re-emits stale plate G-code, its checksum, or that
relationship file, whatever the input archive carried. There is no
archive-member admission step anywhere upstream: the exported member
set is exactly what `_save_model_to_file` (`bbs_3mf.cpp:6418-6910`)
produces.

## Rust destination

The Ares sliced route already follows the same shape: additional
members flow through `saved_assets::load`
(`project/export/saved_assets.rs`), which validates and carries the
ones the writer re-emits (previews, custom G-code, inert cut record,
auxiliary pictures) and refuses the rest. The unsliced saved route
gates earlier, in `unsliced_admitted`
(`project/export/saved_assets/unsliced.rs`): previews, the cut
record, the custom G-code member and the layer config ranges are
admitted to the shared loader; the small preview companion and
`plate_1.json` are dropped; everything else is refused as
"additional saved archive members".

That refusal is wider than upstream in both directions this slice
closes:

- Members the unsliced writer never produces are refused instead of
  dropped: unknown members the importer skips outright, and the
  stale sliced-package members (`plate_1.gcode`, its checksum, and
  the model-settings relationship) that only a sliced export writes.
- This slice admits-and-drops exactly those, selected by the
  writer's member set rather than by junk names: a member is dropped
  when no unsliced writer path emits it — the sliced-package family
  already named for the sliced route by
  `saved_assets::is_saved_sliced_member`, and any other member the
  importer does not dispatch on. Members the writer does produce or
  carry stay on their existing paths: previews, cut record, custom
  G-code and layer ranges still go through the shared loader;
  auxiliary directory members still refuse (upstream re-emits them
  from the extracted directory, a separate deferred slice);
  `.model` splits still go through the build-reachability drop and
  refusal before this gate.

## Included and deferred behaviour

Included: unsliced saved `--export-3mf` (plain and `--repair`, unread
on this route) for saved projects whose only additional members are
unknown members and/or stale sliced-package members.

Deferred, keeping their current refusals on this route: auxiliary
directory members, multi-plate stale G-code members beyond plate 1,
case-variant member names, and the multi-nozzle machine check in
`project_settings::require_single_nozzle`.

## Verification

End-to-end export cases run in both parity lanes against live Native
with the census argv (`--export-3mf export.3mf INPUT`), one witness
per non-re-emitted member kind (unknown member, model-settings
relationship, stale plate G-code). Every census input of these kinds
is multi-nozzle and stops at the deferred single-nozzle check, so
the witnesses start from a tracked single-nozzle project that
already exports byte-equal in both lanes: each test re-exports it
once with live Native and makes one targeted edit inserting the
member kind, byte-copied from a census input of that kind. Ordered
member-name list equality and per-member byte equality under the
existing export harness normalization (`compare_archive_members`,
with only `object_record_permutation` for object records). The
census inputs themselves become witnesses once the single-nozzle
check is lifted.
