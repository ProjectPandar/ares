# Saved sliced selector zero admission and empty-plate failure

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
reads `--outputdir`, `--load-settings`, `--load-filaments`, and
`--min-save` from the CLI configuration at
`src/OrcaSlicer.cpp:1372-1381` without rejecting the combination for a
saved 3MF. It loads the saved project with the selector at
`:1742-1758`. Selector `0` imports all objects and slices every plate;
the slicing loop skips only positive selectors that do not match the current
plate (`:6522-6531`; `src/libslic3r/Format/bbs_3mf.cpp:2202-2220`).

When a sliced plate has no printable object inside the print volume,
`OrcaSlicer.cpp:6562-6573` records
`CLI_NO_SUITABLE_OBJECTS` (`-50`, POSIX exit `206`) with the active
one-based plate number and the generic `CLI_NO_SUITABLE_OBJECTS` reason
`The plate has nothing to slice: it is empty, or no object on it is both
printable and fully inside the print volume.` (`:220`). The failure report
records `plate_index = 1` for the first plate; stderr stays empty unless
arrangement ran without rotations, and the generic failure line is printed
to stdout. A valid single-plate saved archive exits `0` with
`plate_index = 0`, one completed plate with `id = 1`, and, when
`--outputdir` is given, one loose `plate_1.gcode` beside the archive
(`:7181-7192`).

## Ares boundary

`crates/ares-cli/src/export_3mf.rs` rejects non-STL selector `0` through
the early `--slice` guard whenever `--min-save` or `--load-settings` is
present. The separate `--outputdir` and `--load-filaments` guards call
`saved::can_publish` and `saved::can_replace`, whose route predicates
currently require selector `1`. On an empty saved archive without those
options, the selection route reaches `SliceError::NoSuitableObjects`, but
the volume-family arm in `export_3mf.rs` matches only STL input, so the
error falls through to the generic project-export failure (`-13`, POSIX
`243`) instead of Native's `-50` / `206` report.

Admit saved selector `0` under the same saved basename, orientation,
arrangement, and refresh constraints as selector `1`, including an explicit
`--min-save`. Keep the multi-plate guard in
`crates/ares-cli/src/export_3mf/saved.rs` rejecting output-dir,
filament-replacement, and explicit setting/min-save combinations that were
not qualified for multi-plate saved projects. On a single saved plate,
`export_with_report` must forward its publication callback into
`export_selection`, and the selection callback must publish each completed
plate's in-memory G-code before packaging. Map saved selector-`0` volume
errors through the existing `slice_error_to_failure` family with selected
plate index `1`; leave the STL selected index, positive/negative selector
guards, plain 3MF dispatch, malformed archive mapping, and unrelated
validation/volume errors unchanged.

## Acceptance and limits

Use Native-resaved single-plate archives and Native system preset files.
For an empty saved archive, every combination of embedded-only,
settings-only, filaments-only, and combined explicit presets, with and
without `--outputdir`, must match Native exit `206`, stdout, empty
stderr, full normalized failure report (`return_code -50`,
`plate_index 1`, generic empty-plate `error_string`, empty warnings), and
filesystem inventory without an archive or loose G-code. Include
`--min-save` on representative single-plate selector-`0` cases, including
settings/ filaments and output-dir publication.

For a valid single-plate saved archive, selector `0` with the same preset
and output-dir matrix must exit `0`; compare the full normalized report,
archive members, and loose `plate_1.gcode` bytes. Multi-plate selector
`0` without output-dir replacements remains the existing all-plate success
route. Multi-plate selector `0` with explicit settings/filament replacement
or `--outputdir` remains outside this qualification; the deferred
multi-plate refusal for `--min-save` or `--load-settings` is described
under Deferred. Positive selectors, negative selectors, STL inputs, plain
3MF inputs, and unrelated malformed or volume-error paths remain unchanged.

## Deferred

On a multi-plate saved project, `--slice 0` with `--min-save` or
`--load-settings` returns unsupported `--slice`. This new multi-plate
refusal is deferred and no test asserts it in this qualification.
