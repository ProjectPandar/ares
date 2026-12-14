# Saved unsliced export: plate filament map mode

This specification ports the plate `filament_map_mode` write of the
OrcaSlicer 3MF writer to the saved unsliced `--export-3mf` route. The
source boundary is OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

- `PartPlate::init` sets each plate's `filament_map_mode` to
  `fmmAutoForFlush` (`src/slic3r/GUI/PartPlate.cpp:264`).
- The reader applies each stored plate `filament_map_mode` attribute
  except the legacy `Auto`, through
  `ConfigOptionEnum<FilamentMapMode>::from_string`
  (`src/libslic3r/Format/bbs_3mf.cpp:4674-4682`). A name it does not
  know leaves the default in the value that is set. The four names are
  `Auto For Flush`, `Auto For Match`, `Manual` and `Nozzle Manual`
  (`src/libslic3r/PrintConfig.cpp:734-739`).
- The writer emits the plate's mode by enum name for every plate
  (`bbs_3mf.cpp:8507-8510`).

So a saved project whose plate stores `Manual` is re-exported with
`Manual` on that plate, whatever the nozzle count.

## Destination

- `project::plate_config::own_map_mode` reads the mode from the loaded
  plate metadata, as above.
- `export::SavedPlate` carries it, filled by
  `saved_presets::plates::saved_plates`.
- `export::xml::plates::write_plate` emits the plate block's mode in
  place of the constant `Auto For Flush`.

## Deferred and unchanged

- Fresh plates keep `Auto For Flush`: the direct STL route, a saved
  project without plate records, and the sliced package route. The
  sliced route's plate mode is not part of this slice.
- The scene writer (`export/scene/plates.rs`) already copies the stored
  mode. It is unchanged.

## Witness

`tests/parity/shared-mesh-centering/plate-local.3mf`, an admitted
single-nozzle two-plate project, with plate 2's mode edited to `Manual`
in the test. Native (both lanes) and Ares must produce equal archive
members; object records are compared unordered, as in the other saved
export tests. Before this change Ares writes `Auto For Flush` on plate 2.
