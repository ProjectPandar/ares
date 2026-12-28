# Direct-model 3MF export parity

Direct `.stl`/`.obj`/`.amf` `--export-3mf` routes now mirror the upstream
direct-import loop:

- `OrcaSlicer.cpp:8070-8081` appends `--metadata-name`/`--metadata-value`
  entries to both the root `3dmodel.model` metadata and the imported volume
  model. The single-STL unsliced route passes the CLI metadata through instead
  of dropping it.
- `OrcaSlicer.cpp:1940-1967` clones every object of a non-BBL input when
  `--clone-objects` is active, names originals `<name>_1` and clones
  `<name>_N`, gives clones the BBS default extruder 1, and shares the original
  volume mesh pointer. `CliUnsliced3mf` now forwards the per-input clone and
  filament-id arrays into plain geometry loading; `Project::from_cli_models`
  assigns mesh-sharing keys by shared geometry identity so cloned volumes keep
  the original mesh resource path/object id, and `build_plain_load` preserves
  AMF source provenance and offsets on non-fresh clone parts.
- `--load-filament-ids` on direct AMF/OBJ exports registers the object's
  extruder metadata and the project's used-filament set, which makes the
  arrange job persist the computed tower positions (`OrcaSlicer.cpp:5855-5940`).
