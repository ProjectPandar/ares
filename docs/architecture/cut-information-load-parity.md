# Cut Information XML Load Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2062-2065`: `_load_model_from_file` matches `Metadata/cut_information.xml` case-insensitively during archive entry iteration and dispatches to `_extract_cut_information_from_archive`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2718-2773`: `_extract_cut_information_from_archive`:
  - Skips zero-byte entries (`if (stat.m_uncomp_size > 0)` at `:2720`).
  - Parses XML with `boost::property_tree::read_xml` and reads `<objects>` (`objects_tree.get_child("objects")` at `:2728-2731`); malformed XML or a missing `<objects>` root throws and fails the 3MF load (`CLI_INVALID_INPUT`, return code `-6`).
  - Retains the first entry per 1-based object ordinal (`m_cut_object_infos.find(obj_idx)` at `:2740-2744`), ignoring invalid `obj_idx <= 0` and later duplicate ordinals.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7883-7944`: `_add_cut_information_file_to_archive` writes `Metadata/cut_information.xml` only when at least one object has cut identity (`!tree.empty()`).

## Ares Destination Boundary

- `crates/ares-core/src/project/cut_information.rs`:
  - Iterate all case-insensitive `Metadata/cut_information.xml` archive entries in central-directory order (`archive.entry_index(path)`), matching `layer_height_profiles.rs` and `brim_ear_points.rs`.
  - Skip empty entries (`bytes.is_empty()`), propagate XML/root parse errors as `SliceError::InvalidInput` at load time, and keep the first valid entry per 1-based object ordinal across entries.
- `crates/ares-core/src/project/{domain.rs,domain/import_slice.rs,domain/plate_selection.rs,load.rs,load/archive.rs,export/saved.rs,export/scene.rs}`:
  - Remove the obsolete `unsupported_cut_information` flag and its deferred/unsupported export gates.

## Included and Deferred Behavior

- **Included**: Empty 0-byte `Metadata/cut_information.xml`, malformed XML and missing `<objects>` root failing at 3MF load time (`return_code: -6`), and duplicate case-insensitive `Metadata/cut_information.xml` entries retaining first-ordinal semantics.
- **Deferred**: Non-deterministic `miniz` binary-search entry selection (`deps_src/miniz/miniz.c:4276-4310`) when conflicting duplicate case-insensitive entries differ in content; Ares iterates deterministically in archive order.
