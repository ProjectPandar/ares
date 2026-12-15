# CLI filament map mode on saved plates

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) uses
`--filament-map-mode` for both the plate checks and slicing. In
`src/OrcaSlicer.cpp:6724–6736,6924–6926`, the explicit option takes
precedence over the plate for `--slice 0` and `--slice N`. Without the
option, `PartPlate::get_real_filament_map_mode` uses the concrete plate
mode, falling back to the project for `fmmDefault`
(`src/slic3r/GUI/PartPlate.cpp:409–420,5782–5788`). A saved plate with
no mode key keeps the [initial Auto For Flush mode](loaded-plate-filament-map-mode.md).

## Checks before grouping

For multiple physical extruders, `OrcaSlicer.cpp:6768–6812,6819–6907`
uses the explicit head map when supplied and checks the effective mapping
in both manual modes. An unset `filament_printable` bit on a used
filament's mapped head gives −68. Switching to either automatic mode
bypasses that manual check.

- [Manual](selected-plate-manual-volume-map.md) builds the volume map on
  a selected plate with a multi-nozzle rack. Slicing all plates skips
  that step.
- [Nozzle Manual](nozzle-manual-cli-admission.md) requires explicit head,
  nozzle and volume maps on a selected plate with a rack. Slicing all
  plates can use embedded maps. Missing required arguments or a printer
  with multiple extruders and no rack gives −2 before the head check.
- Auto For Match can fail later in grouping. The CLI supplies records
  without tray names (`OrcaSlicer.cpp:6938–6969`), which
  `src/libslic3r/FilamentGroupUtils.cpp:122–153` drops. The multi-nozzle
  Match solver throws for an empty AMS list (`GCode/ToolOrdering.cpp:1828–1829`,
  `FilamentGroup.cpp:1117–1127`). The CLI reports −100 and preserves the
  applied print settings (`OrcaSlicer.cpp:7280–7285`).

## Rust boundary and verification

In `ares-core`, restore the explicit mode in `project/plate_config.rs`
when applying CLI filament maps. Run `project_slice/state/manual_filament.rs`
from `project_slice/state.rs` after the mode and maps take effect. Keep
saved plate metadata, non-CLI slicing and unsliced export unchanged.
Automatic grouping with one nozzle per head remains outside this change.

Use the saved `h2c-manual-hybrid/mixed-high-flow.3mf` and
`h2c-auto-flush-hybrid/right-3-3.3mf` projects. Exercise conflicting and
matching modes, selected and all-plate slices, map presence and head
restrictions. Compare successful ordered G-code bytes with live OrcaSlicer
except for the generator line. For failures compare the process status,
plate, signed result code, message, print settings and absence of G-code.
