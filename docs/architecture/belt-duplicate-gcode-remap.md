# Belt duplicate G-code remap axis

## Decision

Admit a belt remap in which two output axes select the same slicing axis.
Remove only the pairwise-distinctness refusal; the writer remap already
maps each output axis independently.

## Reach through the printer settings

Pinned Native OrcaSlicer is `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

A duplicate selection is reachable in the printer settings at Developer
visibility:

- Each of `gcode_remap_x`, `gcode_remap_y`, and `gcode_remap_z` is defined
  by its own `add_belt_remap` call as an independent enum
  (`src/libslic3r/PrintConfig.cpp:7773-7793`). Every field offers all nine
  values (`pos_x`, `pos_y`, `pos_z`, `neg_x`, `neg_y`, `neg_z`, `rev_x`,
  `rev_y`, `rev_z`) with no linkage to the other two fields, and each field
  is registered in `comDevelop` mode.
- The printer settings tab shows the three fields as separate option rows
  (`src/slic3r/GUI/Tab.cpp:5569-5571`). The tab logic at
  `Tab.cpp:6765-6766` enables or disables each row by belt-printer mode
  only; no row is disabled because another row already selected its axis.

So a Developer-mode user can select, for example, machine X and machine Y
both from slicing X (`gcode_remap_x = rev_x`, `gcode_remap_y = rev_x`).
Hand-edited profiles can carry the same combination.

## Native source boundary

The remap is applied per output axis with no distinctness condition:

- `RemapAxis` (`src/libslic3r/PrintConfig.hpp:349-355`) encodes the source
  axis and sign/reversal for one output axis.
- `axis_remap_enabled` (`src/libslic3r/BeltTransform.hpp:54`) applies the
  remap only for belt printers.
- `GCode::do_export` feeds the three values to the writer independently
  (`src/libslic3r/GCode.cpp:3458-3470`).
- `CartesianKinematics::apply_axis_remap`
  (`src/libslic3r/GCode/MachineKinematics.cpp:7-18`) computes each output
  coordinate from its own remap entry alone.
- `build_gcode_back_transform` (`src/libslic3r/BeltTransform.cpp:48-80`)
  builds one matrix row per output axis from the three values, again with
  no distinctness check.

Native slices the duplicate-axis witness below successfully.

## Ares boundary

Ares refuses the duplicate shape in
`crates/ares-core/src/project_slice/belt.rs:238-241`: when the axis
indices from `remap_axes` are not pairwise distinct, belt admission
returns the `gcode_remap` unsupported-feature error.

The generation path needs no change. `BeltKinematics::apply_axis_remap`
(`crates/ares-core/src/project_slice/belt/kinematics.rs:167-180`) already
selects each output coordinate independently through `remap_axes`, which
is defined at `belt.rs:270-284`. Removing the refusal therefore admits the
duplicate shape through the existing writer remap.

## Witness

The witness uses the tracked stock project
`tests/parity/belt-placement/ir3-v2-single-part.3mf`: the IdeaFormer IR3 V2
machine in a single placement, whose configured remap is
`rev_x` / `pos_z` / `pos_y`. The single targeted in-test edit is
`gcode_remap_y = rev_x`, so machine X and machine Y both select slicing X.

The test slices the edited project with Native first and then requires
complete generator-only byte equality between Native and Ares.

## Scope

This slice removes only the pairwise-distinctness condition in belt
admission. The belt-printer condition for applying any remap, the rotation
angle admission, and every other belt admission check remain in force.
Non-belt prints are unaffected: no remap is applied without belt mode.

If removing the refusal produces a whole-stream mismatch, stop and localize
the first generator difference before extending scope.
