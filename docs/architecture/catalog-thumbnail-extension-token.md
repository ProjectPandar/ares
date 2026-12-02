# Thumbnail extension tokens in project presets

## Upstream boundary

In OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`GCode/Thumbnails.cpp:560–583` (`make_and_check_thumbnail_list`) reads the
extension up to the next `/`. It uses the default for an empty extension
and reports an invalid extension when the first token is unknown.
`PrintConfig.cpp:10046–10072` (`PrintConfigDef::handle_legacy_composite`)
rejects parse errors and writes only the dimensions and canonical format
name for each valid entry. The stock Neptune 3 and 4 machine JSON files
include `COLPIC/#30394F`; their exported projects already contain `COLPIC`.

## Rust destination and scope

`profiles/project_refresh/preset.rs` adapts the loaded project and its
installed catalog to the upstream preset application sequence. Its
re-read of authored machine layers goes through
`project/raw_settings.rs::normalize_loaded_composites` and
`gcode_thumbnails.rs`. Share first-extension-token parsing there with
`options/typed_legacy/thumbnails.rs`, preserving the default and error
handling. Do not change catalog data, refresh policy, dimension parsing,
or thumbnail rendering.

Verify full ordered G-code for stock Neptune 3 and 4 projects against
Native with the unmodified installed catalog. Check that plain PNG and
COLPIC still work and that an unknown first extension is still rejected.
