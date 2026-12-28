# ARD-0136: 3MF export failure report path and saved assemble guard

## Decision

A failed `--export-3mf` writes its `result.json` into the output directory's
report path, not beside the destination 3MF path. The error line still names
the destination (`Project export to out/out/model.3mf failed`), without a
second detail line, matching the native CLI.

The UB3 refusal for `--assemble --export-3mf` on a multi-object or multi-plate
saved BBL 3MF without `--arrange 1` applies only when the saved project has no
stored `<assemble_item>` entries; a project with assembly items exports
through the normal path (`bbs_3mf.cpp:8585-8601`).

## Upstream

- `OrcaSlicer.cpp:535-586` writes `result.json` beside `--outputdir`, while
  the export failure log line names the destination path.
- `OrcaSlicer.cpp:4911-4935`: the UB3 collapse only leaves stale plate
  references when the saved project has no assembly items to fall back on.
