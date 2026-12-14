# Belt modifiers with unused filament slots

On a belt printer, configuring spare filaments must preserve slicing of a
single placement with a parameter modifier. The project uses one nozzle
and one filament, which may occupy any configured slot. This applies to
both ordinary modifiers and precise-seam helpers.

## OrcaSlicer behavior

Paths refer to `src/libslic3r` at OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

- `PrintApply.cpp:1174-1197` associates a modifier with overlapping parent
  regions. A changed setting creates a region. An unchanged setting reuses
  the parent's region. `PrintObjectSlice.cpp:170-174,199-206,226-246` slices
  the volumes with the shared belt transform. `slices_to_regions` partitions
  the parent by intersection and difference at lines 482-496. Neither step
  depends on how many unused filaments the project stores.
- `Format/bbs_3mf.cpp:5436-5438,5464-5468` restores a precise-seam modifier's
  dedicated volume type. `GCode/SeamPlacer.cpp:2131-2141` caches slices of
  strong and weak helpers. `PrintObject::slice_single_volume_regions` uses
  the object's belt transform (`PrintObjectSlice.cpp:1738-1742,1798-1808`).

## Rust boundary

In `crates/ares-core/src/project_slice/belt/volume_admission.rs`, extend
`admits_volumes` to accept `ParameterModifier` in the unused-slot check
only for one printable placement. Keep the nonempty mesh check for every
volume, one nozzle, and exactly one used filament within the configured
range. This compatibility check surrounds the existing region and seam
paths. `project/region_graph.rs` handles ordinary modifiers and
`project_slice/seam_placement.rs` slices precise helpers separately.

Multiple placements with modifiers and spare slots, multiple used
filaments, multiple nozzles and support annotations remain outside this
change. The existing rules for model parts and negative volumes still
apply to copies.

## CLI verification

Slice the same saved projects in Ares and live OrcaSlicer. Cover an
unchanged modifier, a wall-count override, and center and blocked seam
helpers. Exercise both the first and second filament as the only used
slot. Compare the complete ordered G-code, including tool selections and
filament usage, with only the generator line normalized.
