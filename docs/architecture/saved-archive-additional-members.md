# Saved archive member admission on CLI 3MF export

## Scope

Align `saved_assets::load` (and `saved_assets::unsliced_admitted`) with
upstream archive extraction in `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp`
for saved 3MF exports:

1. Match regenerated `Metadata/` text and XML members case-insensitively.
2. Drop unknown / unsupported archive members that the upstream importer skips
   and the exporter never emits.
3. Keep refusing (`deferred("additional saved archive members")`) upstream-
   extracted archive members that Ares does not yet round-trip on export.

## Upstream contract (v2.5.0)

In `_BBS_3MF_Importer::_extract_from_archive` (`bbs_3mf.cpp:2005-2135`):

- **Case-insensitive regenerated `Metadata/` members (`iequals`):**
  - `Metadata/layer_heights_profile.txt` (`:2015-2018`, first ordinal wins at
    `:3028-3048`; canonically regenerated at `:6687, 7971`).
  - `Metadata/layer_config_ranges.xml` (`:2020-2023`; regenerated at
    `:6711, 7994-8048`).
  - `Metadata/brim_ear_points.txt` (`:2024-2027`; regenerated at
    `:6716, 8079`).
  - `Metadata/custom_gcode_per_layer.xml` (`:2083-2086`; canonically
    regenerated at `:9126`).
  - `Metadata/cut_information.xml` (`:2062-2065`; regenerated at
    `:7883-7944`).
- **Unknown / unsupported archive members (`:2132-2134`):**
  - Entries outside all recognized dispatch branches (such as `00000.log`,
    `3D/Objects/*.rels`, `3D/Objects/_rels/*.rels`, or stray top-level /
    nested artifacts) are logged as skipped on load and never written by
    `_BBS_3MF_Exporter`.
- **Extracted members not yet round-tripped by Ares:**
  - Unrecognized `Auxiliaries` / `Auxiliaries/*` paths (`:2115-2119, 9136-9192`).
  - Reachable extra `.model` members outside the loaded volume paths.
  - CAD recipes (`Metadata/orca_cad.bin`, `Metadata/SnapOrca_cad.bin`,
    case-insensitive, `:2046-2060, 7985`).
  - Texture displacement files (`Metadata/texture_displacement/*`,
    case-insensitive prefix, `:2099-2105, 8281-8289`).
  - Unstripped `Metadata/` sliced/calibration files (`Metadata/*.gcode`,
    `Metadata/*.gcode.md5`, `Metadata/*.json`, case-insensitive, `:2120-2131`).

## Ares destination

- `crates/ares-core/src/project/export/saved_assets.rs`: match
  `Metadata/custom_gcode_per_layer.xml`, `Metadata/layer_heights_profile.txt`,
  `Metadata/layer_config_ranges.xml`, and `Metadata/brim_ear_points.txt` with
  `eq_ignore_ascii_case`; drop unknown skipped members (`bbs_3mf.cpp:2132-2134`);
  keep refusing unhandled upstream-extracted members.
- `crates/ares-core/src/project/export/saved_assets/unsliced.rs`: align
  regenerated `Metadata/` member matching to `eq_ignore_ascii_case`.

## Deferred

- Round-tripping arbitrary `Auxiliaries/*` entries outside `.thumbnails` and
  `Model Pictures`/`Profile Pictures` `.webp`, CAD recipes, texture
  displacement assets, and multi-plate preserved `Metadata/*.{gcode,json}`
  members.

## Verification

Native-backed dual-lane (`official` + `seeded`) parity tests in
`crates/ares-cli/tests/orca_parity/export_3mf_sliced/saved_archive_assets.rs`
compare complete exported 3MF archives and validation exit outcomes across
skipped `.rels` / stray files, mixed-case `metadata/LAYER_HEIGHTS_PROFILE.TXT`,
mixed-case `Metadata/Custom_GCode_Per_Layer.XML`, and `validation/cli-exit`
projects carrying `00000.log`.
