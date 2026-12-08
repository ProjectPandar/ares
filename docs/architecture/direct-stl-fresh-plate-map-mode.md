# Direct STL fresh-plate filament map mode

## Upstream boundary

This slice ports the fresh-plate initialization and final configuration order in
`OrcaSlicer/src/slic3r/GUI/PartPlate.cpp:264` and
`OrcaSlicer/src/OrcaSlicer.cpp:6924-6980` to Ares plate application for
non-3MF model inputs, including STL and STEP. `PartPlate::init` initializes a
new plate's `filament_map_mode` to `fmmAutoForFlush`. During slicing, Orca
overlays the plate config on the
resolved print config, reapplies CLI extras, and finally grows the filament
map and normalizes the single-head prefix before `Print::apply`.

Ares applies the fresh-plate mode in `project/domain/plate_selection.rs` at the
`project_slice/state.rs` plate apply boundary. The input kind determines whether
the plate is fresh: every input without an embedded 3MF is treated as fresh.
An explicit mode override already present in the loaded settings has priority
over the plate default. Existing map normalization and
`ToolOrdering.cpp:1769-1804` assignment logic in `options/project_variants`
consume the resulting mode and composed map seed.

## Included behavior

- A fresh plate starts with `filament_map_mode = Auto For Flush`, even when
  the process preset stores `Manual`. Ares applies this rule to STEP as well
  as STL; the Orca CLI does not admit STEP input.
- A non-3MF slice without loaded presets also uses the fresh-plate default.
- The fresh direct STL profile then derives the non-BBL multi-extruder identity
  map from the active physical extruder set, so a two-filament/two-head input
  publishes `filament_map = 1,2` and the corresponding physical map.
- Existing direct STL print-option overrides continue to apply after the fresh
  plate default.

The regression is checked through the public CLI parity path in
`crates/ares-cli/tests/orca_parity`, comparing complete normalized G-code with
Native for the same synthetic direct STL input.

## Deferred behavior

- Forwarding `--filament-map` and `filament_map_mode` arguments through direct
  STL request construction is a separate slice.
- Typed handling for nullable feedrate values is a separate slice.
- Saved 3MF plate metadata, including an explicit Manual mode and map, is not
  changed by this slice.

## Acceptance

The direct STL parity witness must pass in both the official and seeded Native
lanes. It must show the Auto For Flush mode, the identity map for the two
physical heads, and matching complete normalized G-code. The implementation
must preserve the existing CLI option override behavior and keep the parity
root module unchanged.
