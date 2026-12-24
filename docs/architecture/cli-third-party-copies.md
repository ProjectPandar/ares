# Third-party 3MF instance copies and the published marker

## Scope

Split multi-instance objects while loading a non-BBL 3MF unless its root model
metadata carries `orca_published` set to `1`, matching the third-party
instance split of `bbs_3mf.cpp:2140-2185`.

## Upstream contract (v2.5.0)

- `bbs_3mf.cpp:2140-2185` splits every multi-instance object of a file that is
  neither BBL-family (`m_is_bbl_3mf`) nor marked published
  (`_is_published_3mf`): copies are appended as new objects in pop-back order,
  original objects keep instance 0 and their XML name, and each copy is named
  after the file stem when the file has one root object, otherwise after the
  XML object name (`:2140-2185`, `:3758-3763`).
- `bbs_3mf.cpp:1286-1289`, `724-727`: `_is_published_3mf` reads the parse-time
  `orca_published` root metadata entry and compares it to `"1"`.
- The same condition guards the instance split in the plain geometry load path
  (`project/export/geometry/load.rs`), so a published file keeps its original
  multi-instance object and an unpublished file splits it in both slicing and
  walk export paths.

## Ares destination

- `crates/ares-core/src/project/load.rs`: expose root metadata published
  detection beside `is_bbl_family_metadata`.
- `crates/ares-core/src/project/domain/archive_import.rs` and
  `domain/instance_split.rs`: split non-BBL, non-published objects with unique
  object ids, copy names, and model membership matching the existing export
  split.
- `crates/ares-core/src/project/export/geometry/load.rs` and
  `export_stl/geometry.rs`: honor the published marker when deciding whether
  to split and whether a loaded object must have one instance.

## Deferred

- Published-project preset overlays that are GUI-only (loader markers are
  read; the GUI overlay export is unchanged).
- Third-party component graphs beyond the plain single-model build items
  already supported.

## Verification

Native-backed tests rewrite `tests/parity/orca_cli_ender3.3mf` into one plain
third-party file, one with `orca_published` `"0"`, and one with `"1"`, then
compare exit code, stdout, stderr, output inventory, `result.json`, and
complete G-code in both lanes.
