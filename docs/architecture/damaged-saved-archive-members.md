# Damaged extra archive members in saved-project export and browser save

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2924-2945`: `_extract_auxiliary_file_from_archive` reads a non-empty auxiliary member and extracts its bytes. The original export keeps a damaged auxiliary file with the bytes the archive supplies instead of refusing the project.
- `bbs_3mf.cpp:9136-9193`: the exporter writes the extracted auxiliary file back; an unreadable extra member must not abort loading, slicing, saving or opening the project.

## Rust Destination Boundary
- `crates/ares-core/src/project/export/saved_assets.rs::asset_bytes` is the single safe read for extra preview/auxiliary members: it returns `None` when the member cannot be read or is empty, and callers skip that member without `?` propagating the archive error. `saved_assets::load` and `saved_assets::archive_auxiliaries` both use it; `archive_auxiliaries` also skips members whose name cannot be read.
- CLI unsliced/sliced export and browser `PlaterSession::load`, `load_with_profiles` and `import_three_mf` therefore never refuse a project because of a damaged extra member. Readable members keep their previous behaviour.
- The archive reader's checksum policy is owned by W44 TODO 647. When its `ProjectArchive::read_asset` is accepted, `asset_bytes` uses that checksum-free read and the damaged member is written with its original bytes like the original; no second reader is added here.

## Verification
Test the damaged CRC fixture through `--export-3mf`, `--slice 0 --export-3mf`, and the browser session save; all succeed and every readable member matches Native.
