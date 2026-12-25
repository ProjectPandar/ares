# Project archive: directory entries are skipped like other unread members

## OrcaSlicer boundary

- `src/libslic3r/Format/bbs_3mf.cpp:1677-1700` and `:1991-2135`:
  `_BBS_3MF_Importer::_load_model_from_file` walks the central directory
  and selects members by name. A member whose name matches nothing falls
  to the last branch (`:2132-2134`, "skipped, already parsed or a
  directory or not supported"). A directory entry such as `3D/` or
  `Metadata/` is one of these: it is never opened.
- `deps_src/miniz/miniz.c:4167`: `mz_zip_reader_file_stat` only records
  that the entry is a directory. The importer does not read that flag.

`resources/handy_models/OrcaBadge.3mf` and `OrcaSliced.3mf` carry the
entries `3D/`, `3D/_rels/`, `3D/Objects/`, `_rels/` and `Metadata/`.

## Rust boundary

- `project/archive/path.rs`: `PackagePath::zip_member` refused every name
  with a trailing `/` as an empty segment, so the whole project failed to
  load. It now accepts a name made of a valid relative path followed by
  one `/` and keeps the slash in the path, so `3D/` and a member `3D` stay
  two names.
- `project/archive.rs`: `ProjectArchive::open` does not add such a member
  to its entries, as it already does for the empty name. The checks of the
  central and local headers still run for it.

## Included and deferred

Included: names of the form `<valid relative path>/`.
Not changed, still refused although Native skips or ignores them:
`/abs/`, `a//`, `/`, `./`, `../`, `a/../` and every name with a `.` or
`..` segment, a second entry with the same raw name or the same
normalized path, and a directory entry that carries a Unicode path extra
field.

Verification: `runner/empty_zip_member.rs` compares a project with the
added member `3D/` against Native through the API and the command line.
`sweep_parity/stock_project_archives.rs` compares the complete output for
`OrcaBadge.3mf` and the complete refusal (exit 155) for `OrcaSliced.3mf`.
