# 3MF save of cut families

## Native boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`_BBS_3MF_Exporter::_save_model_to_file` (`src/libslic3r/Format/bbs_3mf.cpp:6418`)
writes the model and its metadata in this order:

- model and object meshes (`:6685`),
- layer-height profile (`:6690`), CAD recipe (`:6695`), layer config ranges
  (`:6711`), brim ear points (`:6716`), custom G-code per print z (`:6749`),
- project settings (`:6766`),
- any sliced G-code members (`:6789-6822`),
- `Metadata/model_settings.config` (`:6834`),
- `Metadata/cut_information.xml` (`:6839`),
- `Metadata/slice_info.config` (`:6850`) and
  `Metadata/filament_sequence.json` (`:6856`).

`_add_cut_information_file_to_archive` (`:7883-7944`) emits one
`<objects><object id="N">` record per cut object, where `N` is the
**one-based model-object ordinal**. It emits records only for objects whose
`CutObjectBase` ID is valid (`Model.hpp:577`, `ObjectID.hpp:36-37`; a zero ID
is invalid). Each record carries the object's ID, checksum and connector
count, followed by `<connectors>` with one `<connector>` per volume where
`ModelVolume::is_cut_connector()` is true (`Model.hpp:860-871`); `volume_id`
is the **zero-based volume ordinal**. When no volume is a connector the
`<connectors>` element is absent. When no object is cut the whole member is
omitted.

Connector `type` is an integer (`CutConnectorType`, `Model.hpp:262-267`:
Plug `0`, Dowel `1`, Snap `2`) and both tolerances are `float`. The XML body
is Boost property-tree output with the replacements at `:7918-7934`:
lowercase `utf-8`, one-space object indentation, two-space children, three
space connector records, and no trailing newline after `</objects>`. Float
values use the property-tree stream precision (9 significant digits for
`float`).

On import, `_extract_cut_information_from_archive` (`:2718-2778`) reads the
member case-insensitively and indexes records by their one-based object
ordinal. It skips non-positive object ordinals and duplicate ordinals,
keeping the first, and reads the last `<cut_id>` child if more than one is
present. `_load_model_from_file` applies the records after volumes are
created (`:2317-2334`): the cut identity is stored on the object, and each
connector is attached to its zero-based volume only when its ordinal is in
range; out-of-range or negative connector ordinals are logged and skipped
without discarding valid connectors or the object record. Arbitrary
integer connector types and finite or non-finite float tolerances are read
and written back unchanged, so damaged/partial records (mismatched checksum
or connector count, missing halves, multiple independent IDs, extra or
missing records) are not rejected by the archive writer.

Part subtypes and all volume-side records in `Metadata/model_settings.config`
are independent of the cut sidecar: `_add_model_config_file_to_archive`
(`:8328-8429`, subtype mapping at `:8340-8347`) writes the volume type,
matrix, source provenance, typed per-volume config keys and mesh statistics.
Cut volumes are ordinary model-part or negative-part volumes for that member.

## Rust destination

The generic sidecar reader/writer is
`crates/ares-core/src/project/cut_information.rs`:

- replace the strict `complete_family` acceptance rule with the upstream
  tolerant record reader: one-based object ordinals, duplicate and
  non-positive skip, last `cut_id` wins, zero-based volume bindings with
  invalid ordinals skipped, raw connector `type` preserved, and tolerances
  retained;
- restore identities and connectors onto the loaded `ProjectObject` and
  `ProjectVolume` state without requiring a particular family shape;
- generate the exact member bytes in `write`, including omission when no
  object has a nonzero cut ID and absence of `<connectors>` when there are no
  connector volumes, using 9-significant-digit float formatting; write the
  member under `Metadata/cut_information.xml`;
- keep `unsupported_cut_information` only for sidecars that cannot be read or
  parsed safely (malformed XML, missing required attributes, duplicate
  case-insensitive archive members); those keep the existing typed refusal.

`crates/ares-core/src/project/export/saved_assets.rs` stops treating every
active cut member as inert: the member is recognized as regenerated from the
loaded project (and ignored during saved-archive asset loading) instead of
being validated as a nil-only record. `saved_assets/unsliced.rs` keeps
admitting the member so the unsliced CLI route reaches the same loader.

The generated member flows through the shared package writer rather than
being special-cased in the scene layout:

- `geometry::SavedModel` carries the serialized cut member derived from the
  loaded/scoped `Project`;
- `saved.rs` (`from_saved_selection`/`load_saved`), `scene.rs`,
  `saved_presets.rs`, `sliced.rs`, `sliced/selection.rs`, `arranged.rs` and
  `stl.rs` pass it into `export.rs::write_package`;
- `write_package` emits it after `Metadata/model_settings.config` and before
  `Metadata/slice_info.config`/`Metadata/filament_sequence.json`, matching
  the upstream order at `:6834-6856`.

`scene::write` continues to refuse only `project.unsupported_cut_information`
(malformed/unreadable sidecar). Otherwise the existing scene writer already
emits all five volume subtypes, typed per-volume config keys, source
provenance, painted facets and mesh statistics, so cut parts' part records
are preserved.

## Included and deferred behaviour

Included:

- scene/web Save and resave of projects carrying active, partial, damaged or
  multiple cut-family records;
- CLI `--export-3mf` saved-project archive comparison against Native,
  including exact `Metadata/cut_information.xml` bytes, member ordering and
  `Metadata/model_settings.config` cut-part records;
- save -> reload -> slice parity after the saved project is reopened;
- web Save Project e2e comparing the downloaded archive with Native
  re-exports in both lanes and slicing the reopened download.

Explicitly deferred (existing refusals/limits remain):

- Emboss/parametric shapes: `scene::retain_part_settings` refuses
  `has_parametric_shape` with "text or embossed shapes"; there is no
  shape/text XML payload writer.
- Texture-displacement paint (`paint_texture_0..7`): the loader stores no
  facet annotation for these attributes, so they stay outside the scene
  writer.
- Malformed/unreadable cut sidecars (invalid XML, missing required
  attributes, duplicate canonical member paths) remain typed refusals rather
  than bypassing `unsupported_cut_information`.
- Saved-project STL export keeps its existing refusal of cut information and
  cut connectors; this slice is the project 3MF save/export path.
- Interactive cut authoring, connector editing/re-cut validation and
  piped support for new cut shapes are unchanged by this archive-save slice.

## Verification

- CLI `--export-3mf` archive comparison against Native re-export for a
  saved project with partial/damaged active cut records (including an
  out-of-range connector volume) and for multiple cut objects with independent
  IDs, in both official and seeded parity lanes.
- `PlaterSession` save and reopen/resave compared against Native re-exports
  (member order and per-member bytes), followed by save -> reload -> slice
  G-code parity.
- Web Save Project Playwright e2e comparing the downloaded archive to Native
  re-export in both lanes and slicing the reopened saved archive.
