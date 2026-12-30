# Plain 3MF root cover relationships

## Upstream source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`):

- `src/libslic3r/Format/bbs_3mf.cpp:5168-5173`:
  `_handle_start_relationship` records `cover-thumbnail-middle` and
  `cover-thumbnail-small` root relationships.
- `src/libslic3r/Format/bbs_3mf.cpp:1970-1971`: those paths populate
  `Thumbnail_Small` and `Thumbnail_Middle` metadata items.
- `src/libslic3r/Format/bbs_3mf.cpp:6346-6348`: the metadata items are
  written back as cover thumbnails on export.

## Ares destination boundary

- `project/relationships.rs::Relationships::fill_cover_metadata` fills
  absent `Thumbnail_Small` / `Thumbnail_Middle` metadata from root
  relationships.
- `project/export/geometry/load.rs::prepare_plain` calls it for plain 3MF
  geometry loads; `project/load/graph.rs::model_info` uses the same helper
  for project loads, and `project/load/archive.rs` keeps the metadata for
  geometry decisions too.

## Included and deferred

Included: plain 3MF files with root cover relationships seed thumbnail
metadata and export matching native. Deferred: none.
