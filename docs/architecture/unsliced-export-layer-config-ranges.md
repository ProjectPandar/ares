# Unsliced 3MF export regenerates layer config ranges

## Native boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), the
headless CLI export of a saved project without slicing
(`--export-3mf OUT INPUT`) loads `Metadata/layer_config_ranges.xml`
into each model object's layer config ranges
(`_BBS_3MF_Importer::_extract_layer_config_ranges_from_archive`,
`src/libslic3r/Format/bbs_3mf.cpp:2022-2025` dispatch) and writes it
back through `CLI::export_project` (`src/OrcaSlicer.cpp:8081`,
`:8377-8405`) into `Slic3r::store_bbs_3mf` (`bbs_3mf.cpp:9723`).

The exporter regenerates the member from the loaded ranges
(`_add_layer_config_ranges_file_to_archive`, `bbs_3mf.cpp:7994-8048`,
called at `:6711`): one `<object>` per object with ranges, each
`<range>` carrying `min_z`/`max_z` and the range's options, omitted
entirely when no object has ranges. In the archive it sits after the
layer-height profile (`:6690`) and before the brim ear points
(`:6716`), the CAD recipe aside, and before the custom G-code member
and the project settings.

## Rust destination

The Ares loader already ports the read side:
`layer_config_ranges::load` (`project/layer_config_ranges.rs`, called
from `project/load.rs`) fills each object's ranges. The sliced CLI
route already regenerates the member in upstream order
(`project/export/sliced.rs`: layer-height profile, layer config
ranges, brim ear points, via
`layer_config_ranges::write`).

The unsliced saved route (`project/export/saved_presets.rs::export_saved`)
admits neither half: `unsliced_admitted`
(`project/export/saved_assets/unsliced.rs`) refuses the member with
"additional saved archive members", and its stored members are only
the layer-height profiles and brim ear points assembled by
`layer_height_profiles::stored_members`. This slice completes the
unsliced half, mirroring the custom G-code slice before it:

- `unsliced_admitted` admits `Metadata/layer_config_ranges.xml`
  alongside the plate previews, the inert cut record and the custom
  G-code member.
- `stored_members` emits the layer config ranges between the
  layer-height profiles and the brim ear points, reusing
  `layer_config_ranges::write` exactly as the sliced route does, so
  the unsliced archive keeps the upstream member order. An input
  whose objects carry no ranges exports without the member, as
  upstream does.

Sliced-route emission is unchanged.

## Included and deferred behaviour

Included: unsliced saved `--export-3mf` (plain and `--repair`, unread
on this route) for saved projects carrying the canonical
`Metadata/layer_config_ranges.xml` member.

Deferred, keeping their current refusals on this route: unknown
members, `Metadata/_rels/model_settings.config.rels` and stale sliced
plate G-code members, auxiliary directory members, the case-variant
member name, and the multi-nozzle machine check in
`project_settings::require_single_nozzle`.

## Verification

End-to-end export cases over tracked saved projects carrying layer
config ranges, run in both parity lanes against live Native with the
census argv (`--export-3mf export.3mf INPUT`). Each test first
re-exports the tracked project once with live Native and uses that
Native-generated archive — canonical settings and the member already
regenerated — as the input in both lanes, so the comparison isolates
this route's admission and regeneration from the CLI's separate
settings normalization. Ordered member-name list equality and
per-member byte equality under the existing export harness
normalization (`compare_archive_members`, with only
`object_record_permutation` for object records).
