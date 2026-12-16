# Seam global visibility reuse across shared print objects

## Scope

This slice adds a local memoization of the seam placer's per-mesh
`GlobalVisibility` field for print objects that share toolpaths. It changes
no seam mode, sampling, candidate, alignment, nearest-seam, or emission
behavior. Upstream rebuilds the visibility field for every print object even
when a clone shares another object's sliced layers; this cache removes the
duplicate deterministic computation while preserving identical output.

## Upstream producer

Upstream paths are relative to `OrcaSlicer/src/libslic3r/`.

- `Print.cpp:3314-3358` (`is_print_object_the_same`) decides sharing from
  equal print transforms, volume types and shared mesh pointers, volume
  transforms, annotations, overrides, and the stored layer-height profile.
  `Print.cpp:3360-3380` selects the first earlier matching print object as
  representative, and `Print.cpp:3362-3364` disables sharing for belt
  printers. `Print.cpp:3136-3157` installs the shared object and copies the
  representative's layers.
- `GCode.cpp:4498` initializes the seam placer for the print, and
  `GCode.cpp:8547` places seams during per-object emission.
- `GCode/SeamPlacer.cpp:2115-2123` (`SeamPlacer::init`) loops over every
  print object. Per object it calls `compute_global_occlusion` at `:2151`
  (definition `:986-1105`), gathers candidates at `:2157`, scores candidate
  visibility at `:2164` (`:1668-1681`), and aligns seams at `:2200`. The
  occlusion builder transforms the object's mesh with `po->trafo_sliced()`,
  samples points, builds the ray-casting tree, and raycasts visibility with
  the object's seam mode (`:184-225`). Shared clones therefore repeat the
  same occlusion computation for equal geometry, transform, and mode.

## Ares boundary

- `crates/ares-core/src/project/domain/sharing.rs::shares_print_toolpaths`
  owns the sharing predicate.
- `crates/ares-core/src/project/effective_config/candidates.rs:55-86`
  assigns each `ResolvedPrintObjectConfig.representative` as
  `(source object, transform group)` using an earlier matching object, and
  leaves belt printers with self representatives.
- `crates/ares-core/src/project_slice/seam_placement.rs::apply` currently
  builds `TriangleMesh::from_object` and `GlobalVisibility::from_mesh` for
  every active `placements` entry (`:69-104`), then runs per-object candidate
  gathering, alignment, nearest data, and placement through
  `apply_objects` (`:117-125`).
- `crates/ares-core/src/project_slice/seam_placement/visibility.rs`
  computes the visibility field in `GlobalVisibility::from_mesh` and serves
  read-only queries through `GlobalVisibility::at`.

## Decisions

1. `seam_placement::apply` keeps a cache local to one seam-placement call.
   Entries are keyed by `ResolvedPrintObjectConfig.representative` and the
   derived front-bias boolean. The representative key enforces
   `shares_print_toolpaths` and belt non-sharing through the existing
   resolved configuration; the bias component preserves the distinct
   `spAlignedBack` front adjustment.
2. A representative's transformed triangle mesh, uniform sample stream,
   BVH tree, and visibility values are deterministic functions of its shared
   source mesh, volume and print transforms, and front bias. The visibility
   field is immutable after construction, and `at` performs read-only
   queries, so later print objects with the same key reuse the same field.
3. Only `GlobalVisibility::from_mesh` construction is reused. Candidate
   gathering, per-candidate visibility scoring, overhang and embedding data,
   alignment, precise-seam restoration, nearest-seam plans, loop splitting,
   and emission remain per print object.
4. Inactive seam modes still skip visibility construction. Empty triangle
   meshes still yield no visibility. Per-object cancellation checks and
   `from_mesh` error propagation remain unchanged.

## Included behaviour

- Shared print objects using aligned, nearest, or aligned-back seam modes
  reuse one visibility field per representative and front bias.
- Non-shared print objects continue to compute their own field under their
  own representative key.
- Belt printers remain on their self representatives and compute per print
  object as before.
- Painted seams, precise-seam modifiers, negative volumes, spiral mode,
  rear and random seam modes, and per-instance labels receive no semantic
  change.

## Deferred behaviour

- No layer, perimeter, fill, support, or reversal geometry reuse is added
  here; those boundaries remain independent.
- No caching of candidate polygons, alignment state, or emitted paths is
  introduced.
- The visibility algorithm, sample count, ray grid, mesh decimation, and
  numerical ordering are unchanged.

## Failure modes

- Keying only by source object without transform group or front bias would
  merge distinct meshes or front-biased visibility values and change seams.
- Reusing the whole seam-planning state instead of only the visibility
  field would leak candidates or alignment between objects.
- Sharing on belt printers would ignore per-object `trafo_sliced` and change
  visibility.
- Caching across separate seam-placement calls could retain stale mesh data;
  the cache must remain call-local.

## Verification

- Compare G-code SHA-256 for identical-1, identical-8, identical-32,
  distinct-8, instances-8, instances-32, and witness-158 base versus tip on
  Native-resaved benchmark projects.
- Measure identical-1, identical-8, and identical-32 wall time base versus
  tip with three repetitions and median, using fixed processor affinity.
- Run the shared-object layer parity tests and seam parity tests in both
  official and seeded reference modes with no retries.
- Run formatting, native and wasm Clippy, wasm check, and Windows MSVC
  Clippy.
