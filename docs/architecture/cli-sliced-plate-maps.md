# Plate filament maps in sliced 3MF exports

OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` stores the plate's
own configuration separately from the configuration used for slicing.
This distinction matters when a CLI argument changes the grouping mode.

## Source and destination

- `slic3r/GUI/PartPlate.cpp:264,8548–8552` and
  `libslic3r/Format/bbs_3mf.cpp:4674–4708` initialize each plate with
  Auto For Flush and apply its stored mode and optional maps. Legacy
  `Auto` leaves the default. Heads below one become one and volume types
  above High Flow become Standard.
- `OrcaSlicer.cpp:6724–6736,6924–6926` gives an explicit CLI mode
  precedence for slicing. The stored plate mode survives this choice.
  With multiple extruders in a manual mode, an explicit head map updates
  the plate after normalizing missing heads. Looking up a project map
  alone creates no plate option (`:6769–6812`). On printers with multiple
  nozzles per head, a positive selector stores the synthesized Manual or
  explicit Nozzle Manual volumes before processing (`:6819–6870`).
- `OrcaSlicer.cpp:7117–7132` writes both final print maps back to the
  plate for automatic grouping on multiple extruders. `Print.cpp:4893–4906`
  supplies those maps. Manual volume choices can differ from the final
  G-code values. A single extruder keeps the loaded plate options.
- `PartPlate.cpp:5816–5841,8432–8441` and `bbs_3mf.cpp:8506–8537` store
  the mode, then each present map as space-separated integers. Nozzle
  indices have no separate entry in this block.

In `ares-core`, carry the loaded options in `project/export/package.rs`
using the existing plate parsers. Capture the appropriate volume vector
beside the head map in `project_slice/gcode_emit/archive.rs`. Apply the
CLI setters in `project/export/sliced/plate_maps.rs` and reuse the plate
writer in `project/export/xml/plates.rs`. This replaces the fixed mode
and the head-only output on the sliced path. Leave grouping, existing
handling of previously sliced members, project settings, slice statistics
and filament change sequences outside this change.

## Verification

Resave tracked projects with the Native CLI, then slice and export the
same saved input with both CLIs. Compare complete plate blocks and stable
result fields. Cover automatic grouping with Standard and High Flow,
Manual with absent maps or heads only, selected and all-plate volume
handling, conflicting CLI modes in both directions and a single-head
control. These comparisons detect an invented option, a lost override
or the substitution of a post-process value for a Manual volume.
