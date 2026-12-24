# ARD-0120: STL non-finite vertex admission and downstream refusal

Status: accepted (2026-12-24).

## Context

`deps_src/admesh/stlinit.cpp:297-308` accepts every facet whose vertices are
not NaN; infinite coordinates are stored, and a NaN facet is skipped leaving
the zero-initialized facet slot from `stlinit.cpp:337`. Import repair then
handles that slot as a repeated-corner facet. After repair, a coordinate can
still be infinite when the facet stays connected (`a_overflow_vertex`).

Native's downstream geometry code assumes finite vertices. With a surviving
infinite vertex, its bounding box becomes non-finite, slicing ends with CLI
exit 206 (`No object is fully inside the print volume`), and placement or
sorting compares NaN values; downstream coordinate casts are undefined. This
behaviour is not portable and must not be copied.

## Decision

- STL binary and ASCII readers follow `stlinit.cpp:297-310`: NaN vertex
  coordinates replace the facet slot by the zeroed facet and do not enter the
  read statistics (`min`/`max`, `shortest_edge`, `bounding_diameter`), while
  infinite coordinates are admitted unchanged. Repair and shared-vertex
  extraction run on that facet state.
- `load_model` exposes the repaired indexed geometry `stlinit.cpp` produced,
  including infinite coordinates if they survive.
- Any consumer that builds a project/slicing/export mesh (`ImportedStl::read`,
  STL export geometry, plain 3D format loader, direct STL inspection) checks
  the imported vertices before constructing a volume or output mesh and
  returns the typed `SliceError::NonFiniteStlGeometry` when a surviving
  coordinate is not finite. CLI exit code remains the existing invalid-model
  failure (250).
- The near-by grid conversion of infinite/NaN coordinates is still the
  explicit `i32::MIN` mapping of ARD-0119; that decision remains local to
  import repair and is not changed by this refusal.

## Scope

This applies only to STL import and its immediate export/slice consumers.
Other formats and existing finite mesh pipelines are unchanged.
