# Machine preset thumbnails: the load-time composite conversion belongs to each preset layer

## Problem

A project whose printer preset inherits a bare, format-less `thumbnails`
value slices in the browser with the bare text, while OrcaSlicer's plater
holds the converted text. The tracked witness is the Snapmaker J1 project
`tests/parity/type2-tower-entry-z/j1-two-tools.3mf`: its stored
`project_settings.config` carries `"thumbnails": "300x300/PNG"`, no
`thumbnails_format`, and empty `different_settings_to_system` entries. Its
printer `Snapmaker J1 (0.4 nozzle)` inherits `fdm_idex`, which authors
`"thumbnails": ["300x300"]` and no format; the child authors no
`thumbnails` key at all.

| Route opening the J1 fixture | `; thumbnails` in the slice |
|---|---|
| Native command line, official and seeded builds | `300x300/PNG` |
| Native plater load (`full_fff_config`, preset-select probe) | `300x300/PNG` |
| Browser slice | `300x300` |

Both Native routes print `; thumbnails_format = PNG` as well. The browser
differs by exactly this one line.

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `thumbnails` is a `coString` defaulting to `"48x48/PNG,300x300/PNG"`
  and `thumbnails_format` a `coEnum` defaulting to `PNG`
  (`src/libslic3r/PrintConfig.cpp:8598-8619`).
- `PrintConfigDef::handle_legacy_composite`
  (`src/libslic3r/PrintConfig.cpp:10046-10074`) rewrites a loaded
  `thumbnails` string into the `"{w}x{h}/{EXT}, "`-joined form. The
  extension for an entry that carries none is the loaded
  `thumbnails_format` when that key is present, and `PNG` when it is
  absent or the entry extension is empty
  (`src/libslic3r/GCode/Thumbnails.cpp:546-594`, empty-extension rule at
  `:573-574`).
- The conversion runs at the end of every JSON config load as a whole
  (`ConfigBase::load_from_json`, `src/libslic3r/Config.cpp:1153`), so it
  applies per preset file before inheritance: a vendor sub-file is parsed
  into `entry.config_src` by `load_from_json`
  (`src/libslic3r/PresetBundle.cpp:8434`), and instantiation applies that
  already-converted scalar over the parent config
  (`PresetBundle.cpp:7828`, `:7839`). For `fdm_idex` the authored bare
  `300x300` therefore becomes `300x300/PNG` in the instantiated system
  preset, and the J1 child, which authors no `thumbnails`, keeps it.
- On project load the plater loads the machine slot through
  `load_external_preset` (`PresetBundle.cpp:6325-6328`) and
  `Preset::load_external_config` (`src/libslic3r/Preset.cpp:1090-1113`)
  replaces every key the slot's different-settings list does not hold with
  the base system preset's value
  (`DynamicPrintConfig::update_non_diff_values_to_base_config`,
  `PrintConfig.cpp:12139`, scalar copy at `:12194-12196`). The list always
  holds the identity keys (`PresetBundle::project_different_keys`,
  `PresetBundle.cpp:5525-5532`). With the fixture's empty machine column,
  `thumbnails` is unprotected, so the plater keeps the system preset's
  converted `300x300/PNG`.

## Ares boundary today

Conversion first, refresh second is also Ares's intended order, and two of
its three preset routes already run the conversion:

- The catalog compose path re-inserts the typed builder's
  `present_thumbnails()` for a layer that authors `thumbnails`
  (`profiles/catalog/compose.rs:274-286`); the typed builder normalizes the
  composite.
- The command-line resolved-preset path calls
  `normalize_authored_thumbnails` per layer
  (`profiles/project_refresh/preset.rs:260-280`), which runs
  `normalize_loaded_composites` (`project/raw_settings.rs:148-165`, the
  port of `PrintConfig.cpp:10046-10074`).

The selection-record path does not. `load_config`
(`profiles/project_selection/collection.rs:331-346`) builds each system
preset record by applying `raw.handle_legacy()` per resolved layer — the
per-key rename and array join only — with no composite conversion. The
`fdm_idex` layer's `["300x300"]` becomes the bare scalar `"300x300"` in the
record. The selection refresh then copies that bare scalar over the
project's stored `300x300/PNG` for the unprotected key
(`profiles/project_selection/variants.rs:57-64`), and because the refresh
retained `thumbnails`, binding deliberately does not rerun the conversion
(`project/domain/preset_refresh.rs:80-84`, retained signal at
`profiles/project_selection.rs:150`). The bare text reaches the config
block verbatim.

That this surfaced after release 0.1.80 is explained by the retained
plumbing, not by a record change: before the imported-project refresh was
preserved, the plater path bound with the retained flag hard-coded off, so
the typed builder's composite normalization repaired the bare scalar at
bind time. Preserving the retained text is correct — upstream copies the
preset scalar after its JSON-load conversion
(`src/OrcaSlicer.cpp:3190-3193`) — but it removed the repair that hid the
missing per-layer conversion.

## Included in this slice

- Run the composite conversion per resolved layer in `load_config`, after
  `handle_legacy()` and before the layer is overlaid on the record config,
  for machine presets. Each layer converts with its own
  `thumbnails_format` when it authors one, and with the `PNG` default when
  it does not, mirroring the per-file `load_from_json` conversion
  (`Config.cpp:1153`) that precedes the instantiation overlay
  (`PresetBundle.cpp:7828-7839`). Errors surface as the existing
  invalid-input error for the preset load.
- A web witness: open the J1 fixture in the browser, slice its plate, and
  compare the whole normalized G-code with the Native plater reference
  (preset-select probe capture plus the lane's slice), in both the
  official and seeded lanes. The thumbnails line is asserted by name as
  well as by the whole-file comparison.
- The three tracked-fixture command-line specs that slice this fixture
  (`type2_tower_entry_z`, `cyclic_toolchange_ordering`,
  `tower_sparse_combination`) stay unchanged and green.

## Not included, with reasons

- `profiles/catalog/source_records.rs` `populate` (around `:293-310`)
  also applies only `handle_legacy()` per layer into a document's
  `fields`. No conversion is added there: the consumers of a document's
  stored `fields` are the selection-record builder (converted at its own
  per-layer step above), the catalog compose path (which re-derives the
  thumbnails scalar through the typed builder), and `document_text`
  readers for `alias`, `filament_id`, `printer_model` and
  `printer_variant` (`profiles/catalog.rs:119-124` and its call sites) —
  none of which reads a bare `thumbnails` scalar from stored fields.
- `profiles/fragment.rs:114` (`preserve_default_thumbnails`) is not the
  boundary here: it fires only when no layer authors `thumbnails`, and
  `fdm_idex` authors it.
- The retained no-rerun binding in `project/domain/preset_refresh.rs`
  stays: it is the upstream-faithful half (`OrcaSlicer.cpp:3193`) once the
  record scalar is converted at load.
- A second bare-authored preset witness (Snapmaker A400 `600x600` or
  `fdm_linear2` `300x150`): no tracked project fixture names either
  printer (a scan of every tracked `tests/parity/**/*.3mf`
  `printer_settings_id` finds none), and the boundary is identical — a
  bare authored parent scalar, no format in any layer, empty project
  columns. J1 suffices; generating a project for another printer at test
  time would add a save-route dependency without a new code path.

## Deferred

- The comma-spacing timing divergence between the plater's held text and
  a command-line reload of it (`web/e2e/platerOracle.ts`
  `guiConfigLines`) is a separate, already-modelled upstream fact and is
  untouched.
- Slicing this fixture with the desktop application under Xvfb: the
  desktop binary aborts on EGL display creation there, so GUI evidence for
  this slice is the preset-select probe replay of the plater load, the
  same oracle the web comparisons already use.
