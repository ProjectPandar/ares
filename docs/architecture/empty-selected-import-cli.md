# Empty selected imports on the saved 3MF CLI

## Model read

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
passes `--slice N` to `Model::read_from_file` (`OrcaSlicer.cpp:1575,1758`,
`Model.cpp:467–472`). For an existing positive plate selection, the
importer assembles objects whose IDs occur in the plate's instance map
(`bbs_3mf.cpp:2203–2222,4969,5002`). A stale instance index still lists
its object. The index only affects label assignment (`:2466–2499`).
The importer removes objects left without volumes (`:2503–2516`).

When no objects remain, `Model.cpp:500–501` throws "The supplied file
couldn't be read because it's empty." The CLI prefixes the detail on
stderr with the resolved input path and records `CLI_DATA_FILE_ERROR`
(−6, plate 0) with "The input model file to the slicer can not be parsed."
(`OrcaSlicer.cpp:1999–2002,200,8216–8217`, `utils.cpp:1577–1588`,
`Utils.hpp:48`). This precedes the compatibility report at
`OrcaSlicer.cpp:3005`. No G-code is written.

## CLI boundary

On direct saved-project slicing without replacement presets, check the
selected import immediately after opening the project. Share the object-ID
predicate with `Project::selected_import_objects`. Report the failure with
`CliFailure::admission_error` in the CLI, keeping paths out of core.
Preserve the public core error and message for an empty plate projection.

Leave all-plate import, absent or invalid selections and preset replacement
on their existing paths. A populated import with no printable instance
inside the build volume still reaches `OrcaSlicer.cpp:6560–6573`. It
reports −50 with the selected plate number and ordinarily empty stderr.

## Verification

Run both CLIs in both parity lanes. Use a live Native save of a plain
3MF with arrangement disabled and the tracked two-plate projects with
an empty first plate. Compare exit status, stdout, path-prefixed stderr,
output inventory and all stable `result.json` fields. Exclude only
`prepare_time` and `export_time`, assigned after import at
`OrcaSlicer.cpp:6294,8127`.

Check the populated second plate's ordered G-code, all-plate import of an
off-bed project and explicit selection of the same off-bed object with
a plate record. An entry with a stale instance index must still admit
the object and reach the volume check.
