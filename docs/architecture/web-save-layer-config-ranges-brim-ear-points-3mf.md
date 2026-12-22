# Web/plater 3MF save regenerates layer config ranges and brim ear points

## Native boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
saving a project writes both per-object members from the in-memory
model state (`_BBS_3MF_Exporter::_save_model_to_file`,
`src/libslic3r/Format/bbs_3mf.cpp:6685-6766`), in this order:

- model file (`:6685`),
- layer-height profile (`:6690`),
- CAD recipe (`:6695`),
- layer config ranges (`:6711`),
- brim ear points (`:6716`),
- custom G-code per print z (`:6749`),
- project settings (`:6766`),
- then `model_settings.config` and the remaining metadata.

`Metadata/layer_config_ranges.xml` (`LAYER_CONFIG_RANGES_FILE`,
`bbs_3mf.cpp:240`) is written by
`_add_layer_config_ranges_file_to_archive` (`:7994-8048`, called at
`:6711`). It emits one `<object id="N">` per object carrying ranges
(one-based `Model.objects` ordinal), each `<range min_z max_z>` with
one `<option opt_key>` per key of the range's `ModelConfig`
(`:8018-8034`). When no object carries ranges the tree is empty and
the member is omitted (`:8044`). The XML layout (newlines/indentation)
is produced by the replacements at `:8038-8045`.

`Metadata/brim_ear_points.txt` (`BRIM_EAR_POINTS_FILE`,
`bbs_3mf.cpp:241`) is written by
`_add_brim_ear_points_file_to_archive` (`:8053-8090`, called at
`:6716`). It emits `brim_points_format_version=0\n`, then one
`object_id=<ordinal>|` line per object with points, holding
space-separated `%f` quadruples (position xyz and ear radius) and a
trailing newline; it is omitted when no object has points
(`:8081-8089`).

## Loader boundary

The importer dispatches both members case-insensitively
(`bbs_3mf.cpp:2020-2026`):

- `_extract_layer_config_ranges_from_archive` (`:3053-3109`) reads
  `objects/object@id` with one-based model ordinals; ids `<= 0` and
  duplicate object ordinals are nonfatal skips (`:3067-3079`), range
  bounds are doubles and options are deserialized dynamically
  (`:3081-3105`). The map is associated with objects by ordinal before
  plate selection (`:2235-2238`).
- `_extract_brim_ear_points_from_archive` (`:3111-3179`) strips one
  trailing newline, accepts an optional
  `brim_points_format_version=` header (`:3129-3135`), requires
  `key=value|points` records (`:3141-3155`), skips id `0` and duplicate
  object ids (`:3157-3164`), parses four-value tuples through `atof`
  when the version is `0` (`:3166-3175`), and associates by one-based
  ordinal (`:2240-2242`).

## Rust destination

The read side is already ported and shared by every route:

- `project/layer_config_ranges.rs::load` (called from
  `project/load.rs:263` and `project/load/archive.rs:161`), with
  `LayerConfigRange::decode`, `collect_decoded_ranges` (equal bounds
  overwrite and ranges sort by `(min_z, max_z)` like the upstream
  `std::map`), and `associate` by one-based ordinal.
- `project/brim_ear_points.rs::load` (called from
  `project/load.rs:265` and `project/load/archive.rs:163`), including
  the version header, duplicate/invalid id skips, `atof` tuple
  parsing, and one-based ordinal association.

The write side also already exists in these two modules:

- `layer_config_ranges::write` (`project/layer_config_ranges.rs`)
  regenerates `Metadata/layer_config_ranges.xml` with the upstream
  header/layout, option ordering, and omission rule.
- `brim_ear_points::write` (`project/brim_ear_points.rs`) regenerates
  `Metadata/brim_ear_points.txt` with the version header, `%f`-matching
  six-decimal formatting, and omission rule.
- `layer_height_profiles::stored_members` (`project/layer_height_
  profiles.rs`) assembles the three stored members in upstream order:
  layer-height profile (`:6690`), layer config ranges (`:6711`), brim
  ear points (`:6716`). The CLI saved unsliced and sliced routes
  already use it (`project/export/saved_presets.rs`).

The plater/web Save path (`PlaterSession::save_project` and
`save_project_with_profiles` in `plater/save.rs`, through
`export::write_plater_project` to `project/export/scene.rs::write` and
`project/export.rs::write_package`) is incomplete: `scene::write`
still refuses objects carrying layer config ranges (`scene.rs:58`) or
brim ear points (`scene.rs:61`), passes an empty stored-member list to
`write_package`, and writes only the layer-height profile after the
project settings (`export.rs:238`), unlike upstream's `:6690` position.

This slice:

- `scene::write` admits both members and passes
  `layer_height_profiles::stored_members(project.objects())?` as the
  package's stored members, so the layer-height profile, layer config
  ranges, and brim ear points are all written before custom G-codes
  and project settings in upstream member order.
- `export.rs::write_package` drops the after-settings
  `scene.layer_height_profiles()` emission and the now-unused
  `SceneLayout::layer_height_profiles` helper; cut-information
  emission is unchanged.
- CLI saved routes are unchanged because they already admit and
  regenerate both members.

## Included and deferred behaviour

Included: `PlaterSession` save/resave and web Save Project downloads for
projects carrying `Metadata/layer_config_ranges.xml` and/or
`Metadata/brim_ear_points.txt`; `--export-3mf` archive comparison with
Native; save -> reload -> slice parity after the save.

Deferred, keeping their current refusals/limits:

- Emboss/parametric shapes: `scene::retain_part_settings` refuses
  `has_parametric_shape` with "text or embossed shapes"
  (`scene.rs:164`); no shape/text XML payload writer.
- Cut families: `scene::write` refuses `unsupported_cut_information`
  (`scene.rs:46`); the existing planar cut round-trip is unchanged.
- Texture-displacement paint (`paint_texture_0..7`): the loader stores
  no facet annotation for these attributes, so they stay outside this
  slice.
- Cross-object shared-mesh reuse in scene writes (separate deferred
  web-save item).

## Verification

- CLI `--export-3mf` unsliced archive comparison against Native for a
  saved project carrying both members (plus controls without each
  member), in both official and seeded parity lanes.
- `PlaterSession` save and reopen/resave compared against Native
  re-exports (ordered member list and per-member bytes), plus save ->
  reload -> slice G-code parity.
- Web Save Project Playwright e2e comparing the downloaded archive
  with a Native re-export.
