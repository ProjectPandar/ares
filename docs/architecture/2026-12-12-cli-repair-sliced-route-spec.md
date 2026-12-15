# CLI `--repair` on the sliced routes (top-level surface)

The Native CLI already-existing repair machinery is reused, not duplicated.
This slice admits the transform option on the top-level sliced routes and
applies it per volume before slicing. The `slice` subcommand keeps its
current STL-export-only admission and rejections.

## Upstream ownership and exact stage

- `libslic3r/PrintConfig.cpp:12978`: `repair` is a `coBool` defined by
  `CLITransformConfigDef` (constructor `:12896`), default false.
- `OrcaSlicer.cpp:8223-8226`: `setup` classifies each `read_cli` option into
  actions or transforms by definition set, preserving argv order within each.
- `OrcaSlicer.cpp:4909`: the transforms loop runs before the actions loop
  (`:6297`; the slice action is at `:6441`), so repair lands before slicing
  whatever position `--repair` holds relative to `--slice`.
- `OrcaSlicer.cpp:5246-5261`: when the bool is set, every volume of every
  model receives `volume->repair(true, &stats, &error)` followed by
  `invalidate_bounding_box()`. A failed volume repair only logs a warning
  upstream and slicing continues with the original mesh.
- `libslic3r/Model.cpp:3029-3048`: `ModelVolume::repair` delegates to
  `repair_mesh`, preserving painting, recomputing hulls, and replacing the
  mesh only when modified.
- `libslic3r/MeshRepair.cpp:1185-1213`: `repair_mesh` runs CGAL
  `repair_its` (`:1149-1183`), which drops non-finite-vertex triangles and
  delegates to `repair_soup` (`:1078-1147`).

## `repair_its` branches: ported vs refused here

Ported, through the existing `project/export_stl/repair.rs::exact_cleanup`
(the single-shell exact branch), reused unchanged:

- one vertex-connected shell required (`one_soup`);
- exact coincident-vertex weld by f32 coordinate key, lowest original index
  kept (the `clean_soup` exact step);
- degenerate faces dropped; duplicate faces of the same parity dropped;
- the cleaned soup must already be one closed, consistently wound shell
  (edge-paired, Euler characteristic two);
- the shell must be outward convex with positive volume (the flat-shell
  cutoff shared with `repair_soup`);
- a needed weld on an already closed indexed shell is refused, matching the
  port's existing boundary.

Refused loudly (the port's `unsupported` errors, propagated as run failures;
repair is never skipped silently on a route that requested it):

- more than one vertex-connected shell;
- opposite-parity coincident faces;
- open, non-manifold, or inconsistently wound soup after exact cleanup
  (this includes holes `fill_holes` would close upstream);
- inward, flat, or non-convex shells (this includes most non-convex valid
  models, which upstream leaves unchanged but the port cannot classify);
- non-finite vertices (upstream drops those triangles in `repair_its`;
  the adapter refuses instead of dropping).

Not ported, and therefore unreachable without refusal above: tolerance
border welding (`weld_border_vertices`, `:1093-1103`), parallel soup-unit
repair with orientation repair (`repair_unit`/`orient_soup`/`orient_with_cgal`,
`:1107-1118`), boundary-cycle vertex merging and hole filling
(`:1113-1116`), closed-shell pre-pass (`take_closed_shells`, `:1083`),
local self-intersection removal and shell splitting (`:1125-1145`), flat
shell removal, and final shell resolution (`resolve_shells`, `:1145`).

## When no shell survives repair

After shell resolution, an empty result means the mesh encloses no
volume (`MeshRepair.cpp:1145,1199–1205`). `ModelVolume::repair` works on a
copy and leaves the original volume intact on failure
(`Model.cpp:3029–3048`). The CLI logs a warning and tries the next volume
(`OrcaSlicer.cpp:5246–5258`). The warning is visible at `--debug 2` and
adds no stderr output at the default log level.

For slicing, pass the typed `NoVolume` outcome from `project/export_stl/repair`
to `project/domain/repair.rs` before point compaction. Keep the original
geometry, vertex and triangle indices, face properties and paint. Continue
repairing the remaining volumes. An empty remainder alongside a surviving
shell still counts as a successful repair. Propagate `Unsupported` because
an unimplemented operation cannot prove that no shell survives. The raw
STL and saved project export policies are unchanged.

In both lanes, have Native resave `arrange-hull/duplicate-minimal.stl`,
`duplicate-original.3mf` and `mirror-minimal.3mf`, then run
`--debug 0 --repair --slice 1` on the saved bytes. All three reach the empty-layer
check. Compare exit 156, stdout, the file inventory (only `out/result.json`)
and the full report (return code -100, excluding only elapsed times).
Compare the public API's slicing error and plate settings with Native's
trailing failure diagnostic and report.

At default verbosity Native writes a slicing error to `00000.log` in the
working directory with or without repair. Ares lacks this log entry.
The sliced tests use `--debug 0` on both engines to suppress that file
and compare the entire working directory. Native still writes two Qhull
diagnostic blocks to stderr during import. Ares does not port this
logging. Compare Native stderr with its unrepaired control, identify both
blocks explicitly and require the remaining no-layers diagnostic to match
Ares stderr byte for byte.

## Ares design

Admission (top-level surface only):

- `DirectSliceArgs` gains `repair: Option<bool>` with the subcommand's bool
  forms (bare flag, `=true`/`=false` through `native_bool`, `require_equals`).
  `None` and `Some(false)` never touch meshes.

Core API (no second repair implementation):

- `project/export_stl.rs` exposes the existing `exact_cleanup` through a
  crate-visible wrapper. The STL-export path keeps calling it directly.
- New `project/domain/repair.rs` adapts indexed volume meshes
  (`Point3d` vertices, `[u32; 3]` triangles) to the port's f32/usize form,
  runs the cleanup, and writes faces back. Vertices are never resampled;
  only the coincidence key uses the port's f32 rounding, as on export.
- `Project::repair_volumes` applies the adapter per volume across all
  objects (upstream repairs every model, not only the sliced plate),
  caching by shared geometry identity so volumes sharing one cached mesh
  are repaired consistently. Unchanged faces keep the shared geometry and
  every facet annotation untouched.
- When cleanup changes faces, per-facet state cannot be remapped by the
  port, so a volume with non-empty facet annotations or triangle
  properties is refused (`UnsupportedProjectFeature`) instead of dropping
  paint silently. Only then is the geometry `Arc` replaced, in both the
  volume mesh and its mesh preparation (new setter in `shared_mesh.rs`).
- `LoadedProfileProject::project_mut` and
  `CliPresetProject::repair_volumes` expose the mutation to the CLI layer.

Wiring, in transform position (after load, before slicing):

- Saved project, one plate: `direct_project.rs` calls
  `repair_volumes` after `check_post_process`, before preset composition.
- Saved project, all plates: `PlateOptions` gains `repair: bool` (the
  subcommand conversion sets false, leaving subcommand behavior unchanged);
  `slice_plates::run` calls it right after `check_post_process`.
- Direct STL: `ImportedStl::repair_volume` applies the same per-volume
  adapter to loaded model volumes. The byte-reparse defaults sub-path is
  covered when an imported model exists; when it does not, a requested
  repair refuses loudly instead of being skipped.

## Tests

New parity file under `crates/ares-cli/tests/orca_parity/` (registered beside
`cli_load_custom_gcodes`), fixture `tests/parity/orca_cli_ender3.3mf`:

| Case | Native contract | Counted comparison |
|---|---|---|
| control `--slice 1` | exit 0, G-code | whole-file equality under existing normalization |
| `--repair --slice 1` | exit 0, G-code = control | whole-file equality |
| `--slice 1 --repair` | exit 0, G-code = control (transform phase precedes actions) | whole-file equality |
| `--repair=false --slice 1` | exit 0, G-code = control | whole-file equality |
| refusal: non-convex saved fixture, `--repair --slice 1` | exit 0, G-code present (upstream repair is a classified no-op there) | Ares refuses with the port's reason, no G-code; Native still slices |

The refusal fixture is generated in-test by rewriting the tracked cube
fixture's object model member with a non-convex L-prism mesh, keeping every
other member identical (the synthetic-archive pattern already used by the
STL-export repair tests). Both modes (official and seeded) run the same
file; success cases must match Native whole-file, the refusal case must
match the port's refusal text and produce no plate G-code.

## Deferred

- Saved 3MF and STL exports with `--repair` still refuse `NoVolume`, while Native warns and keeps the original mesh.
- Plate admission for `arrange-hull/duplicate-minimal.3mf` is deferred.
  Even without repair Native reports an empty plate (206, code -50)
  while Ares reaches the no-layers error (156, code -100).
- Subcommand sliced route admission (unchanged here by design).
- The unported `repair_its` branches listed above (tolerance welding, hole
  filling, orientation repair, self-intersection splitting, shell
  resolution) and facet-remap repair for painted volumes.
- Direct-STL byte-reparse defaults sub-paths with no imported model.
