# Selection catalog for helper engines

The slice pool sends each helper engine the project bytes the main session saved, the selected
presets and a catalog. Sending the whole installed catalog makes helper start pay for the cold
Rust `PresetBundle` load of every preset in every installed vendor: on the six-plate project a cold
helper took 18.69 s with the 22,138,381 B full system catalog and 6.74 s with the app's 4,919,879 B
BBL + Orca Filament Library catalog.

`PresetCatalogHandle::selection_catalog_json` returns a catalog containing only what the current
selection needs:

- the selected printer, process and every filament slot;
- each selected preset's `inherits` parent chain and `include` documents;
- the printer `machine_model` entry for a selected printer whose `instantiation` is not `false`;
- for a selected Orca Filament Library filament with empty `compatible_printers`, the non-library
  filament documents sharing its alias that the library exclusion checks (`Preset.cpp:3705-3736`).

User presets keep their `from: User` import form and bundle flag. A selection name that the catalog
does not resolve is skipped: project refresh keeps the project's imported values for that slot
(`Preset.cpp` resolver miss), so no catalog document is needed for it.

`PlaterSession::selection_catalog_json` takes the slice selection JSON. With `from_project` it
resolves the session's selected preset names (the opened selection, or the project settings names
for a session opened without a catalog) and passes them to the catalog. The WASM adapter exposes
`PresetCatalog.selectionCatalogJson` and `PlaterSession.selectionCatalogJson`; `sliceAll` builds
the helper catalog from the main session and sends it with the unchanged
`platerCreateWithProfiles` request. The helper's composition and output bytes are unchanged.

## Verification

`crates/ares-core/tests/selection_catalog.rs` loads the project with the full catalog and again
with the selection catalog, and compares every plate's G-code byte for byte:

| Project | Selection catalog | Plates |
| --- | ---: | ---: |
| six-plate `web/e2e/fixtures/slicePool/six-plates.3mf` | 67,110 B | 6 |
| H2D `tests/parity/brim-extruder-printable/single-pla-right.3mf` | 76,910 B | 1 |
| two-filament user preset on `tests/parity/ordered-brim-owner/plate2-tower-brim.3mf` | 21,765 B | 2 |

All three stay below 300 KB and every plate's G-code matches the full-catalog session. The two-plate
`plate2-tower-brim.3mf` project with its `Creality Generic PLA` name absent from the catalog also
slices both plates through `sliceAll` with the reduced catalog (16,779 B).

A cold helper opening the 16,779 B selection catalog took 81.6 ms on the slice-pool page
(`HELPER_OPEN_MS`), against 18.69 s / 6.74 s before with the full catalogs. Host CPU load during
this measurement was not idle; the helper-open figure is a before/after comparison, not a quiet-host
timing.
