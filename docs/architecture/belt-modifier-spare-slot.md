# Belt modifiers with unused filament slots

On a belt printer, spare filament slots must preserve slicing of a single
placement or by-layer copies of one object with a parameter modifier. The
project uses one nozzle and one filament, which may occupy any configured
slot. This applies to ordinary modifiers and precise-seam helpers.

## OrcaSlicer behavior

Paths refer to `src/libslic3r` at OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

- `PrintApply.cpp:193-218,1956-1959` gives each belt instance a separate
  print object so its layer heights reflect its position. Each copy uses
  the same source volumes. `PrintObject.cpp:4395-4419` applies the
  modifier's settings to its parent region's configuration.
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

In `crates/ares-core/src/project_slice/belt/volume_admission.rs`,
`admits_volumes` requires nonempty meshes, one nozzle and exactly one
used filament within the configured range for a project with spare slots.
`project/region_graph.rs` handles ordinary modifiers and
`project_slice/seam_placement.rs` slices precise helpers separately.

For by-layer copies of one printable source object, require one print
object per placement. Model parts and parameter modifiers may inherit
region settings or override only `wall_loops`. A copy with a cutter still
requires default region settings and cannot include a modifier. Single
placements retain their existing rules, including the [combined cutter
and modifier](belt-negative-volume-and-modifier.md).

Support annotations, separate source objects, by-object printing, multiple
used filaments and multiple nozzles remain outside this change.

## CLI verification

Slice the same saved projects in Ares and live OrcaSlicer. Cover an
unchanged modifier, a wall-count override, and center and blocked seam
helpers. Exercise both the first and second filament as the only used
slot. For two lateral copies using the second slot, compare an unchanged
modifier, a modifier reducing the wall count from two to one, and a
precise-center helper. Compare the complete ordered API and CLI G-code,
including tool selections and filament usage, with only the generator
line normalized.
