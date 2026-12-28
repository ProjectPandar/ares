# CLI orientation marks follow object identity and option position

## Decision

`--orient` is an ordered CLI transform. When it runs, it records a per-object
requirement in a map keyed by the current object id; the first mark for an id
wins (`OrcaSlicer.cpp:4973-5003`). Orientation itself runs after the whole
ordered transform loop, for every object whose id maps to `true`
(`OrcaSlicer.cpp:5270-5288`). Unmarked objects are `false` via the map lookup
at `:5275`.

The saved-instance and multi-input loaders leave objects unmarked until an
`--orient` option runs. In the pinned upstream source the saved BBL 3MF load
marking at `OrcaSlicer.cpp:1769-1773` is commented out, so a later
`--orient 1` marks the loaded objects normally, while objects created by an
`--assemble` that follows an earlier orient mark receive no mark (their
Native ids are fresh) and stay unoriented.

Ares previously reduced this state to a single `orient_after_assemble`
boolean. That boolean could not represent per-object marks, and the
single-STL `--info` fast path ignored it.

## Ares boundary

- Add `CliSavedProjectTransform::Orient(bool)` at the option's argv position
  in `args/saved_transform.rs`; remove `DirectSliceArgs::orient_after_assemble`.
- `Project::apply_cli_transform(Orient(enabled))` records the first mark for
  every current object id in `Project::cli_orient_marks`.
- `Project::apply_cli_transform(Assemble)` assembles and clears marks for the
  replaced objects, matching Native's fresh assembled object id.
- `plater::apply_cli_orientation` consumes the marks and orients only marked
  objects, passing each result to the orientation diagnostic. A project with
  no ordered `Orient` mark (for example the `slice` subcommand) keeps the
  existing orient-all behavior when orientation is requested.
- `DirectSliceArgs::effective_orient` now only reports the request
  (`--orient 1`); the ordered marks decide whether each object or the
  assembled object is oriented.

## Verification

Parity tests compare Native and Ares stdout/stderr and output files for
`--orient 1 --assemble --info` (no orientation table) versus
`--assemble --orient 1 --info` (table plus oriented info), for both a direct
STL and a saved BBL 3MF, and check that `--orient 1 --info` on a saved BBL 3MF
still emits the orientation table.
