# Saved sliced empty selected import is a model read failure

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
reads `--outputdir`, `--load-settings`, and `--load-filaments` from the CLI
configuration at `src/OrcaSlicer.cpp:1372-1381` without rejecting their
combination up front. For a saved `.3mf` input it loads the model with the
explicit `plate_to_slice` selection at `:1742-1758`. The importer assembles
objects for that plate (`src/libslic3r/Format/bbs_3mf.cpp:2059-2080`) and
removes objects without loaded volumes (`:2351-2363`). When the selected
plate leaves no model objects, `src/libslic3r/Model.cpp:500-501` throws
`The supplied file couldn't be read because it's empty.`; the same empty-model
throw exists at `:283` for non-selected loads.

The CLI catches that exception at `OrcaSlicer.cpp:1999-2002`, writes the
resolved input path and exception text to stderr, records
`CLI_DATA_FILE_ERROR` (`-6`, POSIX exit `250`) with
`The input model file to the slicer can not be parsed.`, and exits without
an archive or loose G-code. Explicit preset files are read later
(`OrcaSlicer.cpp:2280-2368`), so replacement flags do not defer the read
rejection.

## Ares boundary

`crates/ares-cli/src/export_3mf/saved.rs` admits a saved project and calls
`project.check_selected_import(1)` only under the embedded-only single-plate
route predicate. That predicate also requires empty settings and filament
replacements. Once an explicit `--load-settings` or `--load-filaments`
replacement is present, the guard is skipped and the same empty selected
import is reported later by core plate projection as
`SliceError::NoSuitableObjects("The supplied file couldn't be read because
it's empty.")`. `crates/ares-cli/src/export_3mf.rs` then maps that error to
project export failure (`-13`, POSIX `243`) instead of Native's model-read
failure.

Run the saved selected-import check for `--slice 1` at admission time,
independently of the embedded-only route predicate, and map its error through
`CliFailure::empty_selected_import`. Keep `selected` unchanged for choosing
the embedded single-plate export route. Do not change core
`NoSuitableObjects` production, the single-plate `--outputdir` /
`--load-filaments` admission guards, other plate selectors, malformed archive
`ModelRead` mapping, or the later print-volume `CLI_NO_SUITABLE_OBJECTS`
(`-50`, POSIX `206`) rejection for a populated model outside the plate.

## Verification

Resave `tests/parity/three-mf-geometry-import/bambu-boundary-absent.3mf`
through Native to obtain a single-plate saved archive whose imported model has
no objects. Run Native first in both official and seeded lanes on the committed
tests. Compare embedded-only, settings-only, filaments-only, and combined
replacements, each with and without `--outputdir`, using Native system X1C
preset files written by the existing parity helper.

All cases must report Native's exit `250`, return code `-6`, generic
`The input model file to the slicer can not be parsed.` result field, resolved
input path plus `The supplied file couldn't be read because it's empty.` on
stderr, and only the input, explicit preset sidecars, and failure
`result.json` (beside the archive destination when `--outputdir` is given).
Neither an archive nor loose G-code is written. Before the fix the embedded-only
controls pass while all replacement combinations fail with Ares exit `243`.
Preserve the existing saved empty-import and output-dir route controls on the
fixed tip.
