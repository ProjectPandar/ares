# 3MF saved emboss/text shape export (chain 2)

## Boundary and upstream behavior

Upstream writes a volume's parametric metadata inside
`Metadata/model_settings.config` when exporting a saved project
(`Format/bbs_3mf.cpp:8300-8430`):

- The model-settings stream uses `double::max_digits10` (`:8300`).
- After the volume config metadata, `to_xml(EmbossShape)` runs, then
  `TextConfigurationSerialization::to_xml`, then `mesh_stat`
  (`:8404-8428`). Shape attributes are emitted in the order
  `filepath`, `filepath3mf`, `scale`, optional `unhealed="1"`,
  `depth`, optional `use_surface="1"`, `transform` (`:10134-10161`).
  Text attributes are emitted in the fixed upstream order with
  optional fields omitted (`:9913-9963`).
- Shape XML escaping uses `xml_escape_double_quotes_attribute_value`
  (`utils.cpp:1661-1685`) for text/style name/font path and
  `xml_escape` then the attribute helper for `filepath` (`:10107-10132`).
- `create_fix` transforms a bbox-centre correction against the
  optional stored fix transform using Eigen `isApprox(..., 1e-5)`
  (`:10070-10105`).
- `3D/*.svg` member bytes are added to the archive while the model
  settings stream is built, therefore after the project settings
  member and before `Metadata/model_settings.config`
  (`:10107-10132`, observed Native output).
- A text element without a shape synthesizes the legacy shape:
  `scale=1e-6`, `unhealed=1`, `depth=0`, identity transform; the
  upstream uninitialized `is_healed` mechanism is not ported, the
  official+seeded measured result is recorded in chain 1's spec.

## Included

- Carry typed shape/text payloads on exported parts and emit shape
  and text XML at the upstream position in `model_settings.config`.
- Re-emit retained SVG bytes before `Metadata/model_settings.config`,
  skip them for `SkipModel` exports, and exclude source `3D/*.svg`
  members from saved extra-member loading because the writer
  regenerates them from the shape payload.
- Remove the saved-route parametric-shape transform refusal and
  silent drop so saved CLI `--export-3mf` matches Native on full,
  text-only legacy, minimal-attribute, SVG and non-translation
  instance fixtures.

## Deferred

- Scene/plater/web Save (chain 3).
- Local filesystem SVG fallback when `file_data` is absent and
  duplicate shared SVG archive members (chain 1 deferral).
