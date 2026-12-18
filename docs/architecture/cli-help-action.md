# `--help` as a CLI action with the success report

Native treats `--help`/`-h` as a normal CLI action (`help` in
`CLIActionsConfigDef`, `PrintConfig.cpp:12787-12791`, `cli="help|h"`), not as a
parser early exit. The action loop prints help and continues
(`OrcaSlicer.cpp:6298-6303`), so later actions still run; for example
`--help --slice 1 --outputdir out input.3mf` slices and writes G-code. Because
the action list is non-empty, `start_gui` (`OrcaSlicer.cpp:1469`) stays false.
The run ends with the shared success report (`record_exit_reson`,
`OrcaSlicer.cpp:8126-8136`): `result.json` goes to `outputdir/result.json` when
`--outputdir` is non-empty, else to cwd `result.json`
(`OrcaSlicer.cpp:535-586`), with plate index 0 and zeroed plate settings when no
slice ran; a failed report open is ignored.

## Upstream and Ares boundary

`PrintConfig.cpp:12787-12791` registers `help`. `OrcaSlicer.cpp:1372` reads
`outfile_dir` from `outputdir`; `:540-544` chooses `outputdir/result.json` or
`result.json`; `:6298-6303` prints help inside the action loop and keeps
running. `--help` does not require an input file.

Ares lets clap auto-handle `-h`/`--help` (`crates/ares-cli/src/args.rs:22,96`),
so the process exits inside argument parsing and never reaches a success
report; `--help` does not satisfy the selection/input requirements
(`args.rs:129,278-279`) and `--help --slice 1` never slices. The other direct
routes (`crates/ares-cli/src/cli_info.rs:64-86`, `direct_stl.rs:28-60`) write
their own reports only when another action runs.

## Change and verification

Disable clap's top-level help flag, add an explicit `help` boolean (`-h`,
`--help`) to `DirectSliceArgs`, accept it as an action for the selection and
input requirements, print help and continue. When help is the only action,
write the `(0, "Success.")` action report to `outputdir/result.json` (or cwd
`result.json`) with `write_action_result`, leaving write failures ignored; other
actions keep writing their own reports without a duplicate.
Parity coverage compares `--help` alone, `-h`, `--help --outputdir out` with an
existing output directory and with a missing one, and
`--help --slice 1 --outputdir out` on a 3MF input.
