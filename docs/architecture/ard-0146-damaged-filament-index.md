# ARD-0146: Projects with one filament index per slot

Date: 2026-12-31. Decided by the user.

## Problem

`filament_self_index` names the slot of every filament column; a slot has one column per nozzle variant of its filament
(X1 Carbon with two filaments: `1,1,2,2`). Ares up to 0.1.119 saved one entry per slot (`1,2`) for a new project with the
shipped filaments of printers with several nozzle variants. All values in these files are complete and right; only the
numbers are wrong. OrcaSlicer refuses them: "Invalid configuration file" (`PresetBundle.cpp:6549-6590`).

## Decision

Opening such a project in the window numbers its columns again (`profiles/project_selection/self_index.rs`). This
diverges from OrcaSlicer for exactly these files. All of the following must hold, otherwise the project is refused as before:

1. The index has one entry per slot, `1..N`, and there are more columns than entries.
2. Every filament the project names is a known preset: a shipped one, one of the user's, or one inside the project.
3. The variants of these presets, one slot after the other, are exactly the project's `filament_extruder_variant`.
   The text alone is not enough: the shipped filaments have twelve different variant lists. Starting a slot where a
   variant repeats gives the right count but wrong slots for 200 of the 1872 combinations of two or three lists.
4. Every option with a value per variant has one value per column. One value per slot is spread first, as
   `normalize_filament_values_to_variants` does for any project (`PrintConfig.cpp:11431-11457`).

The page names `filament_self_index` among the replaced settings. Saving the project writes the right index, and
OrcaSlicer opens the file.

The command line keeps OrcaSlicer's behaviour: it accepts such a file and reads the columns by the wrong index.
