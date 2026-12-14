# Unsliced 3MF export regenerates per-plate custom G-code entries

## Native boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), the
headless CLI export of a saved project without slicing
(`--export-3mf OUT INPUT`) loads `Metadata/custom_gcode_per_layer.xml`
into `Model::plates_custom_gcodes`
(`_BBS_3MF_Importer::_extract_custom_gcode_per_print_z_from_archive`,
`src/libslic3r/Format/bbs_3mf.cpp:3414`, dispatched case-insensitively
at `:2085`, member name at `:244`) and writes it back through
`CLI::export_project` (`src/OrcaSlicer.cpp:8081`, `:8377-8405`) into
`Slic3r::store_bbs_3mf` (`bbs_3mf.cpp:9723`).

The exporter regenerates the member from the loaded entries
(`_add_custom_gcode_per_print_z_file_to_archive`, `bbs_3mf.cpp:9079-9132`,
called at `:6749`): one `<plate>` per loaded plate entry, each
`<layer>` with `top_z`, the `CustomGCode::Type` integer
(`ColorChange` 0, `PausePrint` 1, `ToolChange` 2, `Template` 3,
`Custom` 4, `Unknown` 5; `src/libslic3r/CustomGCode.hpp:17-24`),
extruder, color and extra attributes, and a `gcode` attribute taken
from the composed config for pause and template entries
(`machine_pause_gcode`, `template_custom_gcode`), the literal
`tool_change` for tool changes, and the entry's own `extra` text
otherwise. When no entry was loaded, no member is written. The
member precedes `Metadata/project_settings.config` in the archive.

## Rust destination

The Ares loader already ports the read side:
`plate_custom_gcodes::load` (`project/plate_custom_gcodes.rs`) fills
`Project::plates_custom_gcodes` from the same member. The sliced CLI
route already regenerates it
(`project/export/sliced/selection/custom_gcodes.rs`, admitted through
`SavedArchiveExtras::custom_gcodes` in `project/export/saved_assets.rs`),
and the GUI scene save writes it through the scene seam
(`project/export/scene.rs`, `SceneLayout::custom_gcodes` over
`plate_custom_gcodes::save::write` with the pause/template strings
taken from the raw project config).

The unsliced saved route (`project/export/saved_presets.rs::export_saved`)
admits neither: `unsliced_admitted`
(`project/export/saved_assets/unsliced.rs`) refuses the member with
"additional saved archive members", and its `write_package` call has
no slot for the regenerated entry. This slice completes the unsliced
half:

- `unsliced_admitted` admits `Metadata/custom_gcode_per_layer.xml`
  alongside the plate previews and the inert cut record, through the
  same shared saved-assets loader the sliced route uses.
- `export_saved` regenerates the member with
  `plate_custom_gcodes::save::write` over the loaded
  `plates_custom_gcodes`, taking the pause/template strings from the
  composed raw config exactly as the scene seam does, and hands it to
  `write_package`, which emits it after the stored layer-height/brim
  members and before the project settings, matching the upstream
  member order. An input whose member carries no entries therefore
  still exports without the member, as upstream does.

Sliced-route and scene-route emission are unchanged.

## Included and deferred behaviour

Included: unsliced saved `--export-3mf` (plain and `--repair`, unread
on this route) for saved projects carrying the canonical
`Metadata/custom_gcode_per_layer.xml` member, across all entry types
(color change, pause, tool change, template, custom, unknown) and
plate modes.

Deferred, keeping their current refusals on this route: the
case-variant member name (`Metadata/Custom_GCode_Per_Layer.XML`),
`Metadata/layer_config_ranges.xml`, `Metadata/_rels/model_settings.config.rels`
and sliced plate G-code members, unknown members, auxiliary directory
members, and the multi-nozzle machine check in
`project_settings::require_single_nozzle`.

## Verification

End-to-end export cases over tracked saved projects carrying
per-plate custom G-code entries (pause, color-change, template and
tool-change entries plus two all-types corpus projects), run in both
parity lanes against live Native with the census argv
(`--export-3mf export.3mf INPUT`). Each test first re-exports the
tracked project once with live Native and uses that Native-generated
archive — canonical settings and the member already regenerated — as
the input in both lanes, so the comparison isolates this route's
admission and regeneration from the CLI's separate settings
normalization. Ordered member-name list equality and per-member byte
equality under the existing export harness normalization
(`compare_archive_members`, with only `object_record_permutation`
for object records).
