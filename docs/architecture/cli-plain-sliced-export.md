# Slice and export a plain 3MF

A single plain 3MF can supply the geometry for an all-plates slice and a
sliced archive in the same invocation. The supported combination uses a
machine and process from `--load-settings`, a filament from `--load-filaments`,
`--slice 0`, explicit `--orient 0` or `--orient 1`, a named `--outputdir` and a
basename for `--export-3mf`. The input has no saved project settings or plate
records. The CLI keeps its saved-project and STL routes separate.

## Processing and output

OrcaSlicer v2.5.0 `src/OrcaSlicer.cpp` lines 4973–5002 and 5268–5283 apply
orientation before placement. Lines 6423–6445 record the archive name and
select the plates. The print runs once. Lines 7182–7193 and 7238 write
`plate_1.gcode` in the output directory and mark the slice valid. Lines
7339–7371 and 8081–8082 export the resulting plate data and model.

The archive uses the placed model, its settings and the same G-code as the
loose file. `CLI::export_project` at lines 8388–8405 uses `WithGcode`.
`src/libslic3r/Format/bbs_3mf.cpp` lines 6789–6826 and 9005–9041 write the
digest and G-code member. The Linux success report identifies selector 0
and the completed plate. Compare the full archive member inventory and
contents, the separate G-code and the report against live Native for both
orientations of a right triangular prism. Check saved project and STL
exports as controls.

## Deferred combinations

Only the slice selector, output directory, loaded filaments and forced
orientation checks admit this additional combination. Other selectors,
missing preset kinds, an omitted orientation, missing output directories,
archive paths with directories, multiple inputs and saved-project flag
combinations retain their existing behavior. This change does not extend
support for explicit arrangement, unit conversion, minimum saves, default
filament loading, timelapse, export statistics or unsliced exports.
