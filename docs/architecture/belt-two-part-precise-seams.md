# Precise seams on two belt parts with feature filament assignments

## Upstream behavior

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) separates
filament selection from seam placement in `src/libslic3r`.

- `Print.cpp:689–714` combines region and model extruders.
  `Model.cpp:2690–2700,2713–2742` resolves the part or object assignment
  and returns no extruders for a precise seam volume.
- `PrintObject.cpp:4378–4431` keeps explicit feature selectors when applying
  the part's base extruder. `GCode/ToolOrdering.cpp:150–177` selects the tool
  for each extrusion role. With the model on slot 1 and all six features on
  slot 2, both slots enter the inventory and only `T1` prints.
- `Format/bbs_3mf.cpp:5462–5475` recognizes a typed precise seam modifier and
  restores its dormant settings. `GCode/PreciseSeam.cpp:550–565` classifies
  center as strong and blocked as weak. `GCode/SeamPlacer.cpp:2131–2141`
  slices each helper separately. Removing it can move the seam even when the
  tool and filament lengths stay the same.

## Admission boundary

In `crates/ares-core/src/project_slice/belt/volume_admission.rs`, extend
`admits_two_part_filaments` to accept two nonempty model parts accompanied
by one nonempty precise seam helper with default region overrides. Keep the
existing two-volume case and all other checks in
[Two-part filament selection](belt-two-part-filament-selection.md).

Keep the helper in the source object. `project/region_graph.rs` already
excludes it from region composition, and
`project_slice/seam_placement/precise_seam/cache.rs` uses its mesh to plan
seams. Filament inventory and tool ordering stay unchanged.

## Verification

Slice the saved center and blocked projects and a copy of each with just the
helper part, component and mesh removed. Compare the complete ordered CLI
and public API G-code with live OrcaSlicer, normalizing only the generator
line. Check for a single `T1` command and filament use only on the second
slot. Compare CLI report bytes with only elapsed times normalized, including
both warning fields.

## Deferred

A helper with its own filament selector or another region override stays
outside this admission case. Verification of partial feature assignments
that make both tools print is deferred. Removing an outer wall, inner wall,
sparse infill or internal solid selector can send that role back to slot 1.
