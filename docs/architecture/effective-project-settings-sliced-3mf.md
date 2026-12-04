# Effective project settings in sliced 3MF export

## Status

Architecture specification. The implementation and public parity tests are intentionally deferred until a separate GO.

## Problem

A sliced saved-project export currently writes `Metadata/project_settings.config` from the embedded raw settings map. That map is preserved for source/archive provenance, but it is not the effective configuration that drove slicing.

The accepted K1 witness is a stock single-nozzle project using:

- machine: `Creality K1 (0.4 nozzle)`;
- process: `0.20mm Standard @Creality K1 (0.4 nozzle)`;
- filament: `Generic PLA HF @Creality`;
- `spiral_mode="1"`.

Its four relevant values are currently:

| key | Native sliced output | Ares sliced output |
| --- | --- | --- |
| `retract_when_changing_layer.0` | `"0"` | `"1"` |
| `filament_retract_when_changing_layer.0` | `"0"` | `"nil"` |
| `filament_long_retractions_when_cut.0` | `"nil"` | missing |
| `filament_retraction_distances_when_cut.0` | `"nil"` | missing |

The first two values are changed by spiral-mode normalization. The last two are nullable filament columns that Native retains as nil slots in the saved full configuration even when the source raw map has no entries.

## Upstream contract

The pinned OrcaSlicer source is `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `src/slic3r/GUI/OrcaSlicer.cpp:4226` runs `m_print_config.normalize_fdm()` before the export action. The config passed onward is therefore normalized effective configuration, not the untouched project JSON.
- `src/slic3r/GUI/OrcaSlicer.cpp:8393` passes that config to `store_bbs_3mf` for the sliced package.
- `src/libslic3r/Format/bbs_3mf.cpp:8199-8204` implements `_add_project_config_file_to_archive`; it calls `config.save_to_json(temp_file, "project_settings", "project", SLIC3R_VERSION)` and archives the result as `Metadata/project_settings.config`.
- `src/libslic3r/PrintConfig.cpp:10377-10385` shows the relevant normalization: in spiral mode, both `retract_when_changing_layer` and `filament_retract_when_changing_layer` are assigned false for every slot.
- `src/libslic3r/PrintConfig.cpp:97-139` identifies the three `filament_*` fields as filament-extruder override keys. `PrintConfig.cpp:8796-8810` registers those overrides as nullable options, so a nil override is serialized as a slot value rather than disappearing from the full config.

`save_to_json` is the reference for both the effective values and the output key set. Ares must preserve that contract for the four-key slice without replacing the whole project-settings serialization subsystem.

## Rust seam and scope

The implementation seam is the sliced archive path:

- `crates/ares-core/src/project_slice/gcode_emit/archive.rs::sliced_archive` currently receives `traversal.resolved.views.full` as `settings`, but calls `write_project_settings_raw` with only `facts.project_settings`.
- `crates/ares-core/src/project/export/project_settings.rs::write_raw` currently serializes the raw map, registered full-config defaults, and a narrow saved-project nullable exception.

### Chosen design: overlay effective values onto the raw map

Do **not** switch the writer wholesale to a second serialization of the typed `ProjectSettings`. Do **not** rebuild the full effective configuration from preset layers inside the writer. Instead:

1. Keep the raw map as the base input to `write_raw`. This preserves the existing deterministic key ordering, legacy handling, and all unrelated raw project settings.
2. At the `archive.rs` caller, pass the already-resolved `traversal.resolved.views.full` effective settings to the project-settings writer.
3. In `project/export/project_settings.rs`, clone the raw map and overlay exactly the four effective values before the existing definition-driven writer runs:
   - `retract_when_changing_layer` from the effective project print view;
   - `filament_retract_when_changing_layer` from the effective filament retract-overrides view;
   - `filament_long_retractions_when_cut` from the effective filament retract-overrides view;
   - `filament_retraction_distances_when_cut` from the effective filament retract-overrides view.
4. Convert the typed Boolean/float/nullable vectors into `RawConfigValue` vectors without collapsing `Nullable::Nil`. A nil element must reach `wire_element` as `"nil"`, producing a JSON array such as `["nil"]`.
5. Run the existing `write_raw` definition loop over that overlaid map. The writer continues to provide registered full-config defaults in the same way it does today, while the overlay makes the four target keys present with the values that `save_to_json` would emit.

The overlay is intentionally limited to these four keys. It is a deep, local seam: the caller supplies the effective configuration that slicing already uses, and the writer adapts only the project-config fields whose raw/effective distinction is demonstrated by the witness. It does not create a second preset merge or alter G-code generation.

### Why overlay, not wholesale replacement

A wholesale replacement would require teaching the writer to serialize every typed option, including raw-only project metadata, compatibility fields, legacy aliases, dynamic values, and future registry additions. That would duplicate `save_to_json` semantics and widen this fix beyond the demonstrated divergence.

The existing `write_raw` loop already mirrors the required key-set policy for the rest of the archive: it walks `option_definitions()`, emits present values, emits full-config defaults where the registry marks them, and adds the archive metadata fields. Overlaying the four effective vectors before that loop gives the same observable result as `save_to_json` for this slice:

- effective normalized values replace stale raw values;
- nullable filament columns are present even when the raw saved map omitted them;
- nil nullable elements remain explicit `"nil"` slots;
- unrelated raw values and existing full-config-default behavior remain unchanged.

The implementation must not use `project_config_views::retract::apply` again in the writer. That merge has already happened in `traversal.resolved.views.full`; applying it twice would risk remapping filament slots or changing the runtime view. The writer only projects the already-effective fields into the archive wire representation.

## `saved_unset_retraction` exception

Keep `saved_unset_retraction` as a compatibility exception for its existing six nullable fields that are outside this four-key scope. Do not add the four target keys to that list and do not use the exception as a substitute for effective serialization.

The four target fields are supplied by the effective overlay, including their nil slots. The six existing exception fields retain their current behavior until a broader full-config serializer is authorized. Add a comment making this separation explicit so a future cleanup can retire the exception only when all nullable filament columns are projected from effective configuration.

## Preset ownership and effective source

- `retract_when_changing_layer` is the machine/printer `Bools` option.
- The three `filament_*` fields are nullable filament override options. Their catalog values are merged per filament slot and then materialized through the effective filament map before `traversal.resolved.views.full` is produced.
- The writer must consume the effective view, not independently infer ownership from the raw map. In particular, spiral normalization is already represented in the effective project and filament views, and the cut-retraction enable level has already determined the effective nullable values.

## Witness and control

The later public parity test should exercise both reference lanes:

### Stock witness

Use the K1 spiral sliced export described above in both official and seeded lanes. Assert key-level equality with Native for all four values, in addition to the existing normalized G-code comparison:

```text
retract_when_changing_layer=["0"]
filament_retract_when_changing_layer=["0"]
filament_long_retractions_when_cut=["nil"]
filament_retraction_distances_when_cut=["nil"]
```

### Control

Use a flattened single-nozzle non-spiral control preset with:

```text
spiral_mode="0"
retract_when_changing_layer=["0"]
filament_retract_when_changing_layer=["nil"]
filament_long_retractions_when_cut=["nil"]
filament_retraction_distances_when_cut=["nil"]
enable_long_retraction_when_cut="0"
```

The control starts with all four target keys already in the expected shape. It guards against a test that passes only because the exporter happens to normalize the stock witness, and it verifies that the overlay does not alter already-matching values.

The test should compare parsed JSON key values, not raw member hashes alone. It should retain the standard G-code normalization and the existing official/seeded execution split.

## Deferred GUI path

The GUI project export path is out of scope for this change. Upstream GUI export uses `PresetBundle::full_config`; it is not assumed to share the headless sliced archive writer. Ares `project/export/scene.rs` and its `write_secure` path are likewise not changed by this spec unless code inspection proves that they call the same effective project-settings writer. A separate GUI parity investigation is required before extending the overlay there.

## Non-goals

- Do not change saved multi-part admission (`saved_presets.rs:74`).
- Do not change painted facet mesh import/export or mesh-resource sharing.
- Do not change G-code motion, retraction behavior, preset composition, filament mapping, or the effective-config resolver.
- Do not broaden this change into wholesale `DynamicPrintConfig::save_to_json` emulation.

## Acceptance criteria for the implementation phase

1. The stock K1 spiral sliced export matches Native for all four parsed project-settings values in official and seeded lanes.
2. The non-spiral control remains equal for all four values in both lanes.
3. Existing normalized G-code parity remains unchanged.
4. The output still contains the same unrelated project-settings keys and preserves explicit nil slots for the target nullable filament columns.
5. The six-key `saved_unset_retraction` compatibility behavior remains unchanged.
6. The implementation changes only the sliced archive caller and project-settings writer seam described above; no GUI, saved-route, or painted-mesh code is changed.
