# Directory-qualified `--export-3mf` paths with `--outputdir`

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) treats the
`--export-3mf` value as a path and always prefixes `--outputdir` by string
concatenation when the directory is non-empty. It never rejects a
directory-qualified export path.

## Native behavior

`src/OrcaSlicer.cpp:1372` reads `outputdir` into `outfile_dir`. After slicing
and plate completion, `:7368-7371` applies

```
if (!outfile_dir.empty()) {
    export_3mf_file = outfile_dir + "/" + export_3mf_file;
}
```

before `:8081-8086` calls `export_project`. A directory-qualified value such
as `out/model.3mf` therefore becomes `out/out/model.3mf`. The G-code write at
`:7182-7193` and the success report at `:535-586` still use `outfile_dir`
(the report is `<outputdir>/result.json`, or working-directory `result.json`
when `outputdir` is empty).

When the joined archive destination cannot be opened, the writer logs
`_save_model_to_file:6451, Unable to open the file` and
`Unable to open the file<destination>.tmp` (`libslic3r/Format/bbs_3mf.cpp:6449-6466`),
and `export_project` writes `Project export to <destination> failed` to
stderr (`:8383-8414`). `:8081-8086` records
`CLI_EXPORT_3MF_ERROR` (`-13`, POSIX status `243`, `libslic3r/Utils.hpp:56`)
with plate index `0` and exits. The loose G-code and report remain published.
When `--outputdir` names a directory absent before the run, `GCode.cpp:2904-2908`
creates it and logs `[WARNING]: the parent path <dir> is not there, create it!`
before the archive export runs.

A basename value (`--export-3mf model.3mf`) keeps the existing
`<outputdir>/model.3mf` destination and success path.

## Ares boundary

`crates/ares-cli/src/export_3mf.rs:27` derives
`basename = output.file_name() == Some(output.as_os_str())` and passes it to
the route admission predicates, while `export_3mf/archive.rs:8-19` already
joins `args.outputdir` and the output path by `dir + "/" + output` before
publication. The predicates reject every directory-qualified value before
slicing:

- `export_3mf/plain.rs:9-25` requires `basename`, so the plain 3MF sliced route
  refuses `--slice`.
- `export_3mf/saved.rs:11-52` requires `basename` in `saved_input`, which
  feeds `admits_zero`, `can_replace` and `can_publish`, so saved sliced routes
  refuse `--outputdir` or `--load-filaments` (selector `1`, selector `0`, and
  replacement exports).
- `export_3mf.rs:49-50` requires `basename` in `supports_min_save` for the
  direct STL sliced route, so STL `--min-save` refuses `--min-save`.

The direct STL sliced route without `--min-save`, and all unsliced routes,
already admit directory-qualified paths and match Native.

## Included behavior

Remove the basename restriction from the route predicates so
directory-qualified `--export-3mf` values pass admission on every route that
already accepts their basename form: saved sliced selector `1`, saved sliced
selector `0`, saved sliced replacement or `--outputdir` publication, plain 3MF
sliced export, and direct STL sliced `--min-save`. The destination remains the
existing `outfile_dir + "/" + output` join, including double-prefixed paths
such as `out/out/model.3mf`.

The failure path is unchanged: slice the plate and publish loose
`plate_<N>.gcode` and the report under `--outputdir` before archive
publication; a failed publish logs the writer error lines, writes the
`Project export to <destination> failed` stderr line, records
`CLI_EXPORT_3MF_ERROR` (`-13`, status `243`) with the normalized report, and
leaves the archive absent. Existing basename success and failure behavior,
the STL sliced route without `--min-save`, the report destination, archive
writer, and error text stay unchanged.

## Deferred behavior

Saved `--min-save` combined with `--outputdir` remains refused independently
of the export path, and its admission is outside this qualification. Archive
variants, implicit directory creation beyond the existing G-code parent
policy, and unrelated export options remain unchanged.

## Verification

Compare live Native and Ares runs in both Official and Seeded reference lanes
with identical argv for:

- saved sliced `--slice 1 --outputdir out --export-3mf out/model.3mf` with an
  absent and an existing `out`, checking status, streams, inventory,
  `out/result.json` with timing normalized, loose G-code, filtered diagnostic
  log lines for the parent warning and archive-open failure, and absence of
  the archive;
- saved sliced selector `0` with the same joined destination;
- saved sliced `--load-filaments` with a directory-qualified export path;
- plain 3MF sliced export with explicit orientation and a directory-qualified
  export path;
- direct STL sliced `--min-save` with a directory-qualified export path;
- existing basename controls for saved, plain, and STL routes.
