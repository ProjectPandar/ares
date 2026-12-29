# Saved 3MF backslash preview members

## Upstream source boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Format/bbs_3mf.cpp:2002-2003`: before dispatching archive
  members the importer normalizes `\` to `/` in every member name. Preview
  members stored as `Metadata\plate_1.png` are therefore treated as
  `Metadata/plate_1.png` during load.
- `src/libslic3r/Format/bbs_3mf.cpp:2132-2134`: unrecognized members,
  including names that normalize to an empty or duplicate path, are skipped.
- `src/libslic3r/Format/bbs_3mf.cpp:5160-5165,7084-7115`: root cover
  relationships and exported plate thumbnails use `/` targets.

## Ares destination boundary

- `project/archive/path.rs::PackagePath::zip_member` normalizes `\` to `/`
  before validating the member path; `project/archive/central.rs` and
  `project/archive.rs` keep the normalized path and entry metadata.
- Saved export only emits normalized preview/auxiliary member names.

## Included and deferred

Included: loading and exporting saved 3MFs whose preview members use
backslashes, matching native member selection and names. Deferred: none.
