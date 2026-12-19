# Native cleanup abort handling in the parity harness

This document defines a test-adapter workaround for an OrcaSlicer v2.5.0
cleanup race. It does not change Ares slicing behavior, comparators, result
reports, logs, or ordinary process exit checks.

## Upstream race

The pinned OrcaSlicer source has two paths that remove the same model backup
directory:

- `OrcaSlicer.cpp:487-503` defines `flush_and_exit(ret)`. On Linux it prints
  `<function> found error, return <ret>, exit...` to stdout, flushes both
  streams, stops the callback manager, calls
  `model.remove_backup_path_if_exist()` for every model in `m_models`, and
  returns `ret`. `OrcaSlicer.cpp:8600-8609` returns the `CLI().run` result from
  `main`.
- `OrcaSlicer.cpp:4040-4056` merges multiple input models into one `Model m`,
  assigns `m.set_backup_path(m_models[0].get_backup_path())`, and then runs
  `m_models.clear()`. Destroying the old first model invokes `Model::~Model()`
  at `Model.cpp:231-238`, which calls `Slic3r::remove_backup(*this, true)`.
  `bbs_3mf.cpp:9269-9294` queues a `RemoveBackup` task for that shared path.
  The background `_BBS_Backup_Manager` processes `RemoveBackup` at
  `bbs_3mf.cpp:9474-9482` by removing the `.3mf` file, removing
  `3D/Objects`, and recreating `3D/Objects`.

`Model::get_backup_path` (`Model.cpp:1105-1145`) creates a directory below the
per-user temporary root with a name of the form
`<weekday>_<month>_<day>/<hour>_<minute>_<second>#<pid>#<model-id>` and
initializes `3D/Objects`, `Metadata`, and `lock.txt`.
`Model::remove_backup_path_if_exist` (`Model.cpp:1147-1157`) calls recursive
`remove_all` on that directory, and `Model::set_backup_path`
(`Model.cpp:1174-1186`) reuses or replaces the same path.

When a multi-input error exit reaches `flush_and_exit`, the main thread removes
the backup directory while the background manager is still removing or
recreating `3D/Objects`. `remove_all` can then fail with
`boost::filesystem::remove: Directory not empty [system:39]: "3D"`, aborting
the process with `SIGABRT` after the error report and possibly after the stdout
return line were written. The abort can also truncate diagnostic output such
as `00000.log` or omit the stdout return line. This is an OrcaSlicer
process-internal race; isolating or changing the temporary directory does not
remove it.

## Detection contract

A captured Native process is a cleanup-abort incident only when both hold:

1. The process ended by `SIGABRT` on Unix with no normal exit code: the status
   code is absent and the terminating signal is `6`.
2. Stderr contains both of these exact logical lines, in any order and in
   addition to any other diagnostics:
   - `terminate called after throwing an instance of 'boost::filesystem::filesystem_error'`
   - `  what():  boost::filesystem::remove: Directory not empty [system:39]: "3D"`

The detector must not trigger for a normal nonzero exit, a different signal,
a missing or altered abort line, a different exception, message, system code,
or path component (for example `"3D/Objects"` or a suffixed line), or an abort
line embedded in unrelated text. No stdout line, log size, or exit report is
required for the incident signature.

## Single mechanism: capped Native-only rerun

The previous reconstruction mechanism was removed. There is one mechanism for
this signature: a capped rerun of the Native process only. Output streams are
never filtered or synthesized, and the final incident-free attempt is compared
verbatim by the existing assertions, including its complete stdout, stderr,
result report, log files, and declared outputs. A zero-byte or truncated log
or result report still fails exactly as before.

Only the Native oracle process is rerun. Ares is never rerun, and a whole test
is never rerun. The retry cap is `MAX_NATIVE_ATTEMPTS = 3` in one place
(`crates/ares-cli/tests/orca_parity/runner/native_cleanup_abort.rs`), meaning
one initial attempt plus at most two reruns. The policy is:

1. Run the Native process in attempt 1 inside a fresh attempt sandbox.
2. If the attempt is not a strict cleanup-abort incident, finish with that
   attempt's raw capture. No other failure, timeout, or mismatch is rerun.
3. If the attempt is a cleanup-abort incident and attempts remain, print one
   `ORACLE_INCIDENT` line for that incident and run the next fresh attempt.
4. If the cap is exhausted, print the incident line with `outcome=exhausted`,
   persist the marker, and fail loudly. Generic stage captures report
   `FailureKind::OracleIncident`, which suite classification maps to
   `ORACLE_INCIDENT`; the direct capture helpers panic with the incident
   fields and marker path. No comparison is attempted for an exhausted cap.

Each incident line is a single `ORACLE_INCIDENT` line naming the test, lane,
aborted attempt, next attempt when one will run, outcome, signal, exit code,
and leftover backup directory:

```
ORACLE_INCIDENT test=<test> lane=<official|seeded> attempt=<n> next_attempt=<m|none> outcome=<rerun|exhausted> signal=6 exit_code=<code|none> leftover_backup_path=<path|none>
```

The test name comes from the running test (`std::thread::current().name()` or
the exact-test argument), and the lane comes from `ARES_PARITY_LANE` (falling
back to `ARES_PARITY_SEEDED_REFERENCE=1` for seeded, otherwise official). The
leftover backup directory is the directory matching the child pid under that
attempt's temporary directory, or `none`.

The capture artifact directory contains `oracle-incident.json` whenever at
least one incident occurred. It records every attempt in the rerun sequence,
including the final incident-free attempt or the exhausted attempt:

```json
{
  "schema": "native-cleanup-abort-rerun-v1",
  "test": "<test>",
  "lane": "<official|seeded>",
  "max_attempts": 3,
  "attempts": [
    {
      "attempt": 1,
      "incident": true,
      "signal": 6,
      "exit_code": null,
      "leftover_backup_path": "<path or null>",
      "outcome": "rerun"
    },
    {
      "attempt": 2,
      "incident": false,
      "signal": null,
      "exit_code": 0,
      "leftover_backup_path": null,
      "outcome": "complete"
    }
  ]
}
```

Per-attempt `outcome` is `rerun` for an incident followed by another attempt,
`exhausted` for the final capped incident, and `complete` for the final
incident-free attempt. The marker is removed at the start of a new capture so
it never mixes sequences.

## Attempt sandbox and output remap

Every attempt gets a fresh attempt directory under
`<capture artifact>/attempts/attempt-<n>/`, with its own working directory and
`TMPDIR`. Aborted attempts keep their sandboxes as evidence. Only the final
incident-free attempt is materialized: its files are moved from the attempt
sandbox to the canonical paths, and the aborted attempts' partial outputs never
reach the canonical paths. The command cache stores only the final
incident-free capture and materialized outputs; incident attempts remain in
the command evidence directory and marker.

The Native working directory in the sandbox mirrors the canonical working
directory. Existing directories are materialized as real directories,
recursively, rather than by symlink, so directory entries such as a pre-created
blocker directory behave like a direct Native run for remove, rename, and
unlink operations. Existing regular files that are read-only positional inputs
are exposed by symlink to avoid copying large inputs. Other existing regular
files (mutable output baselines, implicit working-directory outputs
`result.json`, default `00000.log`, and `stl` for `--export-stl`, and any other
pre-created file Native may rename or unlink) are copied into the attempt
sandbox so each attempt starts fresh while seeing the same pre-existing
directory state. A mutable output path wins over read-only input handling when
the same entry is both.

Relative positional input path arguments are rewritten for the Native child to
the canonical absolute path that Native's `resolve_cli_input_path` produces for
a direct run: `system_complete(input).lexically_normal()`, anchored at the
canonical working directory (with preferred separators where the platform uses
them). Native resolves relative terminal inputs against its current working
directory, so this makes diagnostics and result reports name the same original
working-directory path a direct Native run sees instead of the attempt sandbox
path. Positional tokens are rewritten only when they name an existing input or
carry a path-like file suffix; known mode and subcommand tokens (`slice`,
`process`, `mask:<n>`, `project`, `geometry`) and values consumed by the live
option parser are preserved verbatim, so `mask:30` keeps its mask selection.
Other non-path positional tokens are also left unchanged. Absolute input
spellings, supported open-protocol URLs, and all output arguments are left
unchanged; relative inputs that escape the working directory are canonical
absolute inputs in the attempt and need no sandbox mirror.

Relative option values are left unchanged in Native's argv, including their
original relative spelling, so diagnostics and behavior match a direct Native
run. For every non-output option that takes a value, whether separate
(`--key value`) or inline (`--key=value`), the planner examines each
non-empty `;`-separated piece of the value. A relative piece that resolves to
an existing path on the canonical side but not inside the mirrored working
directory is mirrored as a read-only entry at the same lexical relative
location under the attempt working directory's padded ancestor chain. This
covers setting, filament, up-to-date refresh, and assembly-list inputs such as
`--load-settings`, `--load-filaments`, `--uptodate-settings`,
`--uptodate-filaments`, and `--load-assemble-list`, including leading empty
pieces in `;` lists. Missing targets are not synthesized, so missing-file
errors match a direct run. Output option values are excluded because they use
the output remap described below. The working-directory padding counts `..`
components in inline option values as well as separate tokens, keeping every
mirror inside the attempt root; mirrored option-value entries are never
promoted during materialization.

Argument parsing follows Native's `ConfigBase::read_cli` (`Config.cpp:1813-1821`,
`1849-1855`): an inline value is read only from `--key=value`, and an option
takes the next token as its value only when its type is neither `coBool` nor
`coBools`. Boolean options never consume the next token and accept a value only
in `--key=value` form. The harness therefore treats every live boolean option
in `CLIActionsConfigDef`, `CLITransformConfigDef`, and `CLIMiscConfigDef` as a
bare flag, together with the print-option booleans already supplied by the
option registry. The live upstream boolean definitions are:

- `CLIActionsConfigDef` (`PrintConfig.cpp:12757-12873`): `export-stl`, `help`,
  `h` (`help|h` at `PrintConfig.cpp:12787-12790`), `uptodate`,
  `load-defaultfila`, `min-save`, `no-check`, `strict`, `normative-check`,
  `info`, `inspect-mesh`, `inspect-paint`.
- `CLITransformConfigDef` (`PrintConfig.cpp:12946-13004`): `ensure-on-bed`,
  `assemble`, `convert-unit`, `repair`, `ground-largest-face`.
- `CLIMiscConfigDef` (`PrintConfig.cpp:13108-13252`): `downward-check`,
  `export-statistics`, `enable-timelapse`, `allow-multicolor-oneplate`,
  `allow-rotations`, `align-to-y-axis`, `avoid-extrusion-cali-region`,
  `skip-modified-gcodes`, `allow-newer-file`, `allow-mix-temp`.

Definitions inside block comments (`export_svg` at `PrintConfig.cpp:12722`,
`help_sla` at `PrintConfig.cpp:12852`, `single_instance` at
`PrintConfig.cpp:13130`) are not live and are excluded from the set. Any flag
outside the bare-boolean set is treated as taking the following token; this
matches non-boolean options and ensures a missing live boolean would otherwise
consume the next token (for example `--assemble --arrange 0`).

The capture artifact directory created by `command::run_recorded`
(`command-<id>` inside the working directory) is harness state, not part of the
Native working-directory baseline. When that artifact directory is a strict
descendant of the canonical working directory, it is excluded explicitly from
the baseline mirror and from baseline copies made for remapped outputs. If a
remapped canonical output path contains the artifact directory, materialization
preserves the artifact directory and restores it after replacing the canonical
path, so the capture directory and its attempt files remain available. In
addition, the baseline mirror and baseline copies must never descend into an
attempt root: any directory named `attempts` that contains `attempt-<n>`
children is excluded at any depth, including when the capture artifact
directory equals the source working directory or when an earlier capture left
nested attempt trees in the baseline. This bounds mirror work to the real
baseline. Harness-written command-cache trace directories (`cache-command-*`)
are also never copied into a Native attempt sandbox, whether the cache writes
them before or after the child capture; they remain in command evidence rather
than becoming part of the child working-directory baseline.

Materialization walks the mirror recursively. Unchanged baseline copies are
left untouched on the canonical side: a read-only input symlink whose sandbox
entry still links to the canonical path, or a copied entry whose sandbox file
type and bytes still match the canonical baseline. Entries Native created
(sandbox names not present in the baseline), modified (changed type, symlink
target, or bytes), or deleted (baseline names missing from the sandbox) are
promoted: created and modified entries replace their canonical paths, and
deleted entries remove them. Directories recurse so unchanged children are not
replaced by a whole-tree copy, and an unchanged sandbox baseline copy remains
in the attempt evidence while its canonical entry is left untouched.

Only output path flags used by current capture callers are remapped. The
complete allowed list is:

- `--outputdir` (directory)
- `--export-3mf` (file)
- `--export-settings` (file; `-` means stdout and is not a path output)
- `--logfile` (file; empty means the default working-directory log)
- `--export-stls` (directory)
- `--dump-moves` (file)
- `--dump-color-change` (file)
- `--dump-move-dynamics` (file)

The no-path output modifiers `--export-stl`, `--min-save`, and
`--export-statistics` are also allowed; their products live under the remapped
output directory, exported file, or fresh working directory. Relative output
paths that stay inside the working directory keep their original argv spelling
so diagnostics still name the original relative path; the fresh sandbox working
directory isolates them and the final attempt's files are moved back into the
canonical working directory.
Absolute output paths and relative output paths that escape the working
directory are rewritten to attempt-local paths for the child and moved to their
canonical targets from the final incident-free attempt. Existing baseline
state at a remapped output path is copied into the attempt sandbox; the final
attempt replaces the canonical output path.

Any supported output path flag may resolve to the canonical working directory.
A relative value that normalizes to the working directory, including literal
`.` or inline `--flag=.`, keeps its original spelling and maps to the fresh
sandbox working directory; an absolute spelling of the working directory is
rewritten to the sandbox working directory. Native resolves these paths against
its cwd: `outputdir` is read as a raw string (`OrcaSlicer.cpp:1372`) and
concatenated as `outputdir + "/result.json"` (`OrcaSlicer.cpp:535-541`) and
`outputdir + "/plate_N.gcode"` (`OrcaSlicer.cpp:7184-7190`), `export_stls` is
passed directly to `export_models` (`OrcaSlicer.cpp:6405-6409`), and file outputs
such as `export_3mf` resolve against the working directory when no `outputdir`
is set (`OrcaSlicer.cpp:7369-7371`). Running the child in the sandbox cwd
therefore preserves Native resolution for every output path flag, and the
resulting outputs are materialized back to canonical cwd. Empty output path
values still fail loudly.

`-o` is not a live Native output flag: the `output|o` definition is inside the
block comment at `PrintConfig.cpp:13125-13134`, `OrcaSlicer.cpp:8206` parses the
command line through `DynamicConfig::read_cli`, and `Config.cpp:1823-1828`
rejects an unknown option with `Invalid option --o`. The live directory option
is `outputdir` (`PrintConfig.cpp:13147-13151`). The Ares CLI slice command owns
`-o` (`crates/ares-cli/src/args/slice_args.rs:113-127`) and runs without Native
attempt planning. Any other output-producing flag passed to a Native capture
fails loudly in the planner; it is never silently ignored. This includes
`--output`/`-o`, `--pipe`, `--export-slicedata`, any other `--export-*` flag,
and any other `--dump-*` flag. A planner failure reports the unsupported flag
and fails the capture as an infrastructure error.

## Capture points

The shared detector and rerun loop live in the parity harness and wrap only
Native captures at these boundaries:

- `crates/ares-cli/tests/orca_parity/cli_no_check.rs::run`, only for the Native
  engine; the Ares call runs directly and is never wrapped or retried;
- `crates/ares-cli/tests/orca_parity/direct_stl_slice/positional.rs::compare`,
  only for the Native engine; the Ares call runs directly and is never wrapped
  or retried;
- `crates/ares-cli/tests/orca_parity/runner/command.rs::run_recorded`, only
  when the executable being launched is the Native oracle (`ARES_ORCA_BIN`, or
  the repository wrapper when that variable is unset). Ares CLI invocations
  such as `slice -o`, `tools/chain-probe/role-filament-map.sh`,
  `three-mf-import`, the test binary, and other non-Native helpers run through
  direct file-backed capture without attempt planning or retries;
- `crates/ares-cli/tests/orca_parity/runner/native_command.rs::run` and `run_with`,
  which wrap raw Native `Command` invocations while preserving program, cwd,
  arguments, and environment. Native-only multi-input captures route through
  this adapter in `cli_assemble.rs::run_maybe_native` (including
  `cli_assemble/list_*` and `cli_assemble/ordinary_arrange_modifiers.rs`),
  `cli_export_settings_stl_routes.rs`, `cli_mtcpp.rs`,
  `cli_non_bbl_3mf.rs`, `direct_stl_plate_action.rs`,
  `direct_stl_print_options_support.rs`, `direct_stl_slice.rs`,
  `direct_stl_slice/machine_preheating.rs`, `export_3mf/saved_multi_object.rs`,
  `export_3mf_sliced/invoke.rs`, `export_statistics.rs`, and
  `export_stl/process.rs`;
- `crates/ares-cli/tests/orca_parity/export_stl/native_runner.rs::export`,
  the direct `run_capped` boundary for Native exports in `export_stl.rs`
  (including `export_stl/repair_route.rs`);
- `crates/ares-cli/tests/orca_parity/export_stl/process.rs::{run_inputs,
  run_process_with, run_after_import}`, the shared export-STL capture boundary
  for single- and multi-input Native runs. Multi-input Native runs reserve the
  shared backup path under the attempt `TMPDIR`, and leading-3MF runs keep the
  preset FIFO/backup handshake inside each attempt sandbox.

Native boundaries call `native_cleanup_abort::run_capped`, so `AttemptPlan::create`
and `materialize` apply to every attempt in the capped sequence, not only to
reruns after an incident. Direct non-Native captures write their live output,
status, and lifecycle files in the command artifact directory with the
canonical working directory as cwd, preserving directory identity and path
coherence for harness helpers and their descendants. Other raw
`Command::new(runner.bin())` sites under `crates/ares-cli/tests` were audited and
are single-input runs (or non-model `--version`/processor invocations), so they
cannot reach the multi-input merge race; they retain direct capture.

Raw captured stdout, stderr, lifecycle status, and attempt evidence remain
available in the capture artifact directory. Generic stage captures keep
`FailureKind::OracleIncident` distinct from input rejections and ordinary
process failures. No fixed wall-clock timeout is added; existing stage
timeouts remain unchanged.

## Checks

Harness tests must cover recorded incident byte streams replayed through the
rerun path, including zero-byte logs and missing stdout flush lines. They must
verify the exact signature negatives, the three-attempt cap, cap exhaustion
failing loudly, one rerun line per incident with test/lane/attempt fields, the
marker recording every attempt, fresh per-attempt working/tmp/output
directories, aborted partial outputs never reaching canonical paths, and only
the final incident-free attempt's files being moved to canonical paths. Tests
must also cover output remap of the listed flags and loud failure for every
other output flag, verify result reports and logs are still compared verbatim,
and verify Ares is never wrapped by the rerun mechanism. Additional coverage
must exercise the positional direct-STL layout whose artifact directory equals
the source working directory, an output flag equal to cwd (relative `.`, inline
`--flag=.`, and an absolute spelling), `-o` bypass for Ares/non-Native helpers
versus loud Native rejection, preservation of positional mode tokens such as
`mask:<n>`, nested attempt-tree exclusion at any depth, `cache-command-*` trace
exclusion, and non-Native child directory identity. They must also cover
escaping relative option values in separate, inline, and `;`-list forms, verify
that missing option values remain absent, that Native argv spelling is unchanged,
that escaping output values are not mirrored as inputs, and that inline `..`
padding keeps mirrors inside the attempt root.
