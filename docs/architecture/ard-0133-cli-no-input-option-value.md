# ARD-0133: CLI option values may consume the only input path

## Decision

An option that takes a value accepts the next token even when it is the only
positional input, so the run has no input files. The CLI must admit that
shape instead of rejecting it in argument parsing. The native run then follows
the normal action loop: `--export-stl` with no models is a successful no-op,
`--export-settings` to a file still writes the effective settings JSON to that
path (which can be the swallowed input path) while `-` prints them, the
success report is written, `--export-3mf` fails with `CLI_PROJECT_EXPORT_ERROR` (243), and a
`--slice` selection over zero models follows its normal result. Precheck and
error closures must not index `args.inputs[0]` when the input list is empty.

## Upstream

- `OrcaSlicer/src/OrcaSlicer.cpp:8221-8226` collects action/transform flags by
  presence and does not require a positional input for every action.
- `OrcaSlicer.cpp:6380-6510` runs each action over the loaded model list.
- `OrcaSlicer.cpp:7589-7620` / export actions skip work when no model exists.

## Scope

`DirectSliceArgs::inputs` no longer requires a positional path when one of the
value-taking action options (`--export-slicedata`, `--load-slicedata`,
`--load-filament-ids`, `--skip-objects`, `--slice`) or `--export-settings` /
`--export-3mf` is present. Empty-input precheck is skipped, and the direct STL
route returns a successful empty result for actions that do not need a model.
