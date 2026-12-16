# Saved-project triangle limit for all plates

`--mtcpp <n> --slice 0` applies the triangle limit to each plate of a saved
3MF project before exporting any plate. Reuse the count and ordered flag
handling described in [Direct STL plate triangle limit](cli-mtcpp.md).
Omission and zero disable the limit. A limit after `--slice` does not affect
that slice.

## Source boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Format/bbs_3mf.cpp:4629–4634,4953–4969,4986–5004`
  loads plate IDs and their saved model-instance membership. Multiple
  instances of a shared mesh on one plate each contribute their facets.
- `src/OrcaSlicer.cpp:6289,6297,6394–6395` reads the limit in action order.
  `:6445,6555–6579,6610–6641` classifies instances and counts model-part
  facets independently on each plate. The first total strictly greater
  than the nonzero limit aborts the precheck. `:7047–7055,7289–7292`
  complete that pass on all plates before processing and exporting any
  G-code from a multi-plate project.
- Failure uses `CLI_TRIANGLE_COUNT_EXCEEDS_LIMIT` (`:229,6637–6641`),
  return code −59 (process status 197), and the failed one-based plate
  index. The Linux `result.json` (`:535–574`) has no `sliced_plates`
  because no plate has been exported. Top-level layer height, wall loops,
  and sparse infill density are those already recorded by a preceding
  plate's precheck (`:6924–6932`); they remain zero if the first plate fails
  the limit. On success `:7174,7181–7193,7259–7275` report the per-plate
  triangle counts and export `plate_<index>.gcode`.

## Rust destination

Pass the parsed limit from the Native-style saved all-plate CLI route
(`ares-cli`'s `direct_stl` dispatch and `direct_project`) into the existing
plate preflight in `ares-core::project_slice::cli_plates`. Use
`state::apply_plate` and `state::print_volume::inside_triangle_count`, the
existing rewrite over the imported model-part meshes. Reuse the typed
`TriangleCountExceedsLimit` error, preserve the failed plate index, and
retain the already-recorded fields in the CLI's batch failure report. Do
not publish G-code during admission or add the limit to print settings.

Selected saved `--slice N` is specified in
[Saved selected-plate triangle limit](cli-saved-selected-mtcpp.md).
Combined export actions, other import formats, `--mstpp`, and diagnostic
log emission are outside this slice. Direct STL
and the Ares `slice` subcommand retain their existing behavior.

## Public verification

Use a saved two-plate project with one 12-facet cube on plate 1 and two
instances of a 12-facet cube on plate 2. A limit of 23 must abort at plate 2
with no output G-code; 24 must export both files and report counts 12 and
24. Check a post-action limit of 23 and controls consisting of an unmodified
single-plate project and an ordinary two-plate project. Compare status,
stderr, output inventory, the complete Linux report after existing
wall-clock normalization, and the whole ordered G-code bytes after
existing generator normalization, against both Native reference modes.
