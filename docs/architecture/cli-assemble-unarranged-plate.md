# Unarranged fresh assembly export keeps the plate free of instances

## Decision

With `--assemble --arrange 0`, Native leaves the pre-assemble plate record
untouched for fresh STL/plain inputs: no `model_instance` is written for the
new `Assembly` object. With arrangement enabled (or omitted), arrangement
rebuilds plate membership and writes the assembled instance. A saved project
already carrying plate records keeps them.

Ares' assemble package writer always emitted the assembled identity in the
plate record, producing a superfluous `<model_instance>` for fresh inputs on
the unarranged unsliced route.

## Ares boundary

In `export_cli_assemble_3mf`, when arrangement is disabled, the input is not
a saved project, and the export is unsliced, clear the assembled project's
plate instances before packaging. Arranged and sliced exports retain their
existing plate records.

## Verification

Parity tests compare Native and Ares archive members for
`--assemble --arrange 0 --export-3mf` on a fresh STL and plain 3MF, with the
arranged and saved-project controls.
