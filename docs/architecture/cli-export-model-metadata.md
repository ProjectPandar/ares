# CLI model metadata for 3MF export

This slice ports the top-level `--metadata-name` / `--metadata-value` options
(`OrcaSlicer.cpp` CLI run path) into the existing Ares 3MF export writer. It is
a source-cited rewrite slice of the upstream CLI and `bbs_3mf` writer boundary,
not a new pipeline: argv parsing stays in `ares-cli`, and the metadata merge
and serialization live in `ares-core` beside the current fixed tag list, which
acts as the temporary shell around the upstream `std::map` metadata contract
until this slice replaces its emission with the map merge.

## Upstream boundary

Source of truth: OrcaSlicer v2.5.0
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

| Source | Required behavior |
| --- | --- |
| `src/libslic3r/PrintConfig.cpp:13235-13246` | `metadata_name` and `metadata_value` are `coStrings` options in `CLIMiscConfigDef` ("Metadata name/value list added into 3MF"), spelled `--metadata-name` / `--metadata-value` with `;`-separated list operands. |
| `src/libslic3r/Config.cpp:1874-1894` | Vector CLI values chain across repeated occurrences; each occurrence is deserialized with `ConfigOptionStrings` semantics (`;` split). |
| `src/OrcaSlicer.cpp:1561-1569` | When the two lists differ in size, `CLI::run` logs the mismatch, records `CLI_INVALID_PARAMS`, and exits before reading any input file. Shell status is 254 (`-2`), stdout is `run found error, return -2, exit...`, and `result.json` (when an output directory is given) carries return_code −2, plate_index 0, and the invalid-parameters error string. |
| `src/OrcaSlicer.cpp:8062-8079` | In the `export_to_3mf` branch, immediately before `export_project`, the lists are copied to `model.md_name` / `model.md_value` only when `metadata_name` is non-empty. Without `--export-3mf` the values have no effect on slicing output. |
| `src/libslic3r/Model.hpp:1723-1724` | `Model::md_name` / `md_value` hold the pair lists. |
| `src/libslic3r/Format/bbs_3mf.cpp:7234-7312` | `store_3mf_model` seeds `metadata_item_map` (`std::map<string,string>`) from the loaded model's items, overwrites the standard tags, erases slicer tags for minimal publishes, merges each metadata pair as `metadata_item_map[md_name[i]] = xml_escape(md_value[i])` (later duplicates win; a pair naming a standard key such as `Designer` overrides it), then serializes in ascending key order, escaping each value again at write time and emitting the `OrcaSlicer` tag right after the `Application` entry. Keys are emitted unescaped. |

Value escaping is therefore two-stage for metadata values: escape on map
insertion, escape again on serialization. A value containing `&` or `<`
appears double-escaped in `3D/3dmodel.model`. Standard tag values in the
current Ares writer are escaped once; plain values are unaffected by the
second pass, and this slice applies the two-stage rule to merged metadata
values (including an override of a standard key) without changing the
existing standard-tag emission.

## Ares destination boundary

- `crates/ares-cli/src/args.rs` (`DirectSliceArgs`): two append-style,
  `;`-delimited list fields for the top-level route only. The Ares-only
  `slice` subcommand is not extended.
- `crates/ares-cli/src/main.rs`: when the two lists differ in size, the
  direct route returns the existing invalid-parameters failure before any
  dispatch, matching the upstream pre-input validation point and exit shape.
- `crates/ares-core/src/slicer_context.rs`: the paired lists ride the
  existing `SlicerContext` builder/accessor pattern (as `allow_mix_temp`
  does) so saved-project sliced export reaches them through the context it
  already receives.
- `crates/ares-core/src/project/export.rs`: `Sliced` gains the metadata
  pairs; `write_package` forwards them to the model writer. The arranged
  direct-STL export entry (`export_arranged_sliced_3mf`) accepts the pairs
  explicitly; unsliced and scene export entries keep empty pairs.
- `crates/ares-core/src/project/export/xml.rs` (`main_model`): builds the
  current ordered standard entries, merges each metadata pair in list order
  (replace on key match, otherwise insert at the sorted position among the
  standard keys), preserves the synthetic `OrcaSlicer` line after
  `Application` and the loaded-version `OrcaSlicer` entry in key order, and
  writes metadata-origin values with the two-stage escape. Keys are written
  unescaped, matching upstream.

## Included behavior

- Top-level `--metadata-name` / `--metadata-value` intake (`;` lists,
  repeated-flag append) on the direct route.
- Equal-size validation before input loading with the native exit shape
  (254, invalid-parameters `result.json`, plate_index 0).
- Metadata merge on the sliced `--export-3mf` routes (saved-project
  selection and arranged direct-STL export), including standard-key override
  (`Designer`), duplicate-name last-wins, sorted key placement, and
  two-stage value escaping.
- Omitted flags leave the exported model metadata unchanged.

## Deferred behavior

- `--makerlab-name` / `--makerlab-version` are ported by the MakerLab
  section below; the Ares-only `slice` subcommand twin stays deferred.
- Ares-only `slice` subcommand flags.
- Unsliced, saved-preset, and scene export routes carrying metadata pairs
  (they share `write_package`/`main_model`; wiring them is a follow-up once
  the sliced routes land).
- Metadata names that need XML name escaping (upstream emits keys raw).
- The seeded-item and minimal-publish erasure cases in
  `bbs_3mf.cpp:7238-7283` beyond the loaded-version entry the current writer
  already emits.
- Unsliced multi-object `--export-3mf` admission, which the current writer
  refuses separately from this slice.

Verified by public-API parity tests through the CLI binary in both canonical
lanes (official and seeded) on the tracked `compatible.3mf` fixture: matched
pairs on sliced export (new key, standard-key override, escaping, duplicate
last-wins, repeated-flag append), the size-mismatch refusal, matched pairs
without export (inert), and the omitted-flags control. The wider 3MF export
cohort must show no pass-to-fail change against the base in both lanes.

## MakerLab name and version on sliced 3MF export

This section ports the top-level `--makerlab-name` / `--makerlab-version`
options (`OrcaSlicer.cpp:1641-1647,8062-8067`) through the same sliced
`--export-3mf` seam as the metadata pairs above. The slice stacks on the
accepted metadata slice `96da344fda`; the premise was measured on the
sibling Strings tip `1ab0d56ada` (shared `c2b2c35add` ancestry) and
re-measured on this base. Ownership of the pair sits with this slice;
the earlier spec-only holdings are retired.

| Source | Required behavior |
| --- | --- |
| `src/libslic3r/PrintConfig.cpp:13223,13229` | `makerlab_name` and `makerlab_version` are `coString` options in `CLIMiscConfigDef` with empty defaults, spelled `--makerlab-name` / `--makerlab-version`. |
| `src/libslic3r/Config.cpp:1907-1910` | The `coString` CLI branch stores the operand verbatim (no unescaping, no comma splitting); detached and `=` forms both work (`Config.cpp:1849-1855`). |
| `src/OrcaSlicer.cpp:1641-1647` | `CLI::run` reads both values into locals before loading. |
| `src/OrcaSlicer.cpp:8062-8067` | In the sliced export branch, immediately before `export_project`, `model.mk_name` and `model.mk_version` are assigned **only when `makerlab_name` is non-empty**; a version supplied alone assigns nothing. |
| `src/libslic3r/Model.hpp:1721-1722` | `Model::mk_name` / `mk_version` hold the pair. |
| `src/libslic3r/Format/bbs_3mf.cpp:200-201,7285-7291,7301-7306` | The writer inserts `MakerLab` / `MakerLabVersion` into the sorted `metadata_item_map`, each only when non-empty and escaped at insertion, before the metadata-pair merge at `:7293-7299` (so a metadata pair naming `MakerLab` would override it), then escapes again at serialization. These inserts sit outside the `!sub_model` seed block in `_add_model_file_to_archive` (`bbs_3mf.cpp:7159`), so every object sub-model file carries the same entries as the main model file (measured). Measured placement: after `License`, before `ModificationDate`; measured double escape: `A & B` writes as `A &amp;amp; B`. |

Destination boundary, mirroring the metadata pairs:

- `crates/ares-cli/src/args.rs` (`DirectSliceArgs`): two scalar string
  fields for the top-level route only; repeated occurrences are last-wins
  (measured upstream). The Ares-only `slice` subcommand is not extended.
- `crates/ares-cli/src/args/saved_transform.rs` (`model_metadata`):
  under the `OrcaSlicer.cpp:8062` non-empty-name condition, the gated
  `MakerLab` pair (and `MakerLabVersion` when non-empty) heads the
  metadata pair list handed to the existing context/export seam. The
  context and `Sliced` keep their metadata-slice shape; the writer
  merges then replicate the upstream order exactly (makerlab inserts
  before the metadata pairs merge, sorted placement, two-stage
  escape), so a same-named metadata pair still overrides it. The mesh
  writer (`project/export/xml/mesh_model.rs`) merges the same pair list
  beside the version marker for each object sub-model file.

Included behavior is the sliced `--export-3mf` routes (saved-project
selection and direct-STL sliced/arranged export sharing those seams):
name-only, name+version, detached form, version-only condition, two-stage
escaping, repeated last-wins, omission control, and inertness without
`--export-3mf`. Deferred: the empty-operand spelling, single-dash
spellings, unsliced export routes, MakerLab tags seeded from a loaded
input, and minimal-publish interaction.

Witnesses compare the **whole archive** through the existing sliced-export
comparator (`compare_sliced_archives`, generated-by normalization only) on
the tracked GUI-saved `tests/parity/custom-gcode-overview/two-plates.3mf`
fixture, whose omission control already matches Native whole-archive in
both lanes (measured: 14 members, no byte diffs after banner
normalization). The wider sliced-export cohort must show no pass-to-fail
change against the base in both lanes.
