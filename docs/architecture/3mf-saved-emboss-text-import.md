# 3MF saved emboss/text shape import and retention (chain 1)

## Boundary and upstream behavior

OrcaSlicer stores embossed volume metadata inside each `<part>` of
`Metadata/model_settings.config` under raw qualified names (Expat is
non-namespace-aware):

- `slic3rpe:shape` (`Format/bbs_3mf.cpp:449-483`, handler
  `:4327-4358`, reader `:10162-10196`): `scale`, `unhealed` (`1` means
  not healed; omitted means healed), `depth` (approximately zero reads
  as `10`), `use_surface` (`1` true), optional `transform` (12
  column-major numbers, `:625-661`; empty/absent leaves no stored
  correction), optional `filepath` and `filepath3mf`.
- `slic3rpe:text` (`:449-483`, serializer/readers `:9897-10047`,
  handler `:4298-4321`): text, font style name/path/type, optional
  char/line gaps, line height, optional boldness/skew, per-glyph flag,
  alignment names or legacy single-digit indices, optional collection,
  family, face name, style and weight. When a text element is seen
  without a preceding shape element, upstream synthesizes a legacy shape
  via `read_old` (`:10049-10068`).
- SVG data members start with `3D/` and end with `.svg`
  (`:2529-2531`). Extraction (`:3388-3415`) attaches file bytes to
  already-parsed shape metadata only when the SVG member precedes
  `Metadata/model_settings.config` in archive order; a later member is
  dropped by Native itself (measured). `to_xml` (`:10107-10161`) writes
  `filepath` only when non-empty, always writes `filepath3mf` when the
  in-archive path is non-empty, and emits the SVG member before the
  model settings member.
- Legacy `text_info` (`:5040-5120`) is parsed only enough to reject the
  mixed legacy/new case; otherwise it is ignored.

## Current Ares gap

`XmlRole::ModelSettings` validation (`project/xml/element.rs:13-28`)
requires unbound element namespaces and rejects every Native-written
`slic3rpe:shape` / `slic3rpe:text` with
`invalid project model settings XML: unexpected or unresolved XML namespace`.
`part_metadata.rs:28-31,45-58` maps local-name `shape`/`text` to
`PartSettings::has_parametric_shape` and drops attributes and SVG bytes.
`ProjectVolume` / `ProjectDocuments` hold neither the typed payload nor
extracted SVG data.

## Contract (included)

- Model settings XML validation treats ModelSettings like non-namespace
  Expat: prefixed elements do not fail namespace validation; only raw
  `slic3rpe:shape` and `slic3rpe:text` part children are parsed (raw
  prefix matching; unqualified and other-prefixed elements are ignored
  as Native does).
- Parse and retain typed `EmbossShape` (scale, healed flag, depth,
  use_surface, optional fix transform, optional `SvgFile` paths/data) and
  `TextConfiguration` (full style/font properties) on the loaded volume,
  including legacy text-without-shape synthesis with the measured stable
  `unhealed=1` result (upstream `HealedExPolygons::is_healed` is
  uninitialized in `read_old`; the mechanism is not ported, the
  official+seeded measured result is recorded here as an ARD note and
  will be verified by later writer chains).
- Extract `3D/*.svg` members in archive order and attach bytes only when
  the member precedes `Metadata/model_settings.config`, storing them so
  scene saves can re-emit them later.
- CLI saved-project load and slice accept Native-written shape/text
  projects and produce the same slice output as Native.

## Deferred

- Writing shape/text XML and SVG members in `--export-3mf` saved routes
  (chain 2) and scene/plater/web Save (chain 3); the existing scene
  refusal and saved-route refusal/silent drop remain until those chains.
- Malformed/edge SVG fallback from a local filesystem path and duplicate
  shared SVG member handling.
- Legacy `text_info` fields.
