# CLI `--assemble --export-3mf` saved plate pictures

## Upstream source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`):

- `src/OrcaSlicer.cpp:4974-4999,7406-7471`: the CLI assemble/export path
  retains saved archive assets for a single saved 3MF when it does not
  arrange or slice.
- `src/libslic3r/Format/bbs_3mf.cpp:8556-8567,9190-9195`: saved plate
  thumbnails and auxiliary members are copied into the exported archive;
  `bbs_3mf.cpp:7093-7124` writes the matching root relationships.
- An arranged assemble export drops the saved plate pictures; an
  unarranged single-object assemble export keeps them.

## Ares destination boundary

- `project/export/assemble/request.rs::AssembleArchiveAssets` carries saved
  previews and auxiliary members.
- `project/export/assemble.rs` loads them through
  `project/export/saved.rs::saved_extras_from_input` and
  `project/export/geometry.rs`, then passes them to the package writer for
  unsliced single saved exports.
- `project/export/assemble/package.rs::saved_plates_for_unsliced` keeps the
  effective plate metadata for those plates.
- `crates/ares-cli/src/assembly/export_3mf.rs` passes no archive assets on
  the non-saved list route.

## Included and deferred

Included: `--assemble --export-3mf` keeps saved plate pictures/auxiliary
members like native, and drops them when `--arrange 1` is requested.
Deferred: none.
