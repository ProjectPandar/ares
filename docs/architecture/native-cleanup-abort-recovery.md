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
the process with `SIGABRT` after the error report and the stdout return line
were already written. This is an OrcaSlicer process-internal race; isolating
or changing the temporary directory does not remove it.

## Detection contract

A captured Native process is a cleanup-abort incident only when all of these
hold:

1. The process ended by `SIGABRT` on Unix with no normal exit code: the status
   code is absent and the terminating signal is `6`.
2. Stderr contains both of these exact lines as logical lines, in any order
   and in addition to any other diagnostics:
   - `terminate called after throwing an instance of 'boost::filesystem::filesystem_error'`
   - `  what():  boost::filesystem::remove: Directory not empty [system:39]: "3D"`
3. The last stdout line is the `flush_and_exit` line
   `run found error, return N, exit...`, where `N` is a canonical decimal
   signed 32-bit integer produced by the macro.

The detector must not trigger for a normal nonzero exit, a different signal,
a missing or altered abort line, a different exception, message, system code,
or path component (for example `"3D/Objects"` or a suffixed line), or an abort
line embedded in unrelated text. When condition 3 is missing, malformed, or
not the final line while conditions 1 and 2 hold, the capture is still a cleanup
abort incident, but it cannot be reconstructed.

## Reconstructed comparison

For a reconstructed incident, the Native exit code used by comparison becomes
`N & 0xff` (for example `-52` becomes `204`, `-64` becomes `192`). The detector
returns stdout with the matched final `flush_and_exit` line removed and stderr
with the two exact abort lines removed. Every other stdout and stderr byte
remains subject to the existing strict comparison. `result.json`, log files,
declared outputs, and all other assertions remain unchanged. A zero-byte or
truncated Native log or result report must still fail exactly as before.

Each capture writes `oracle-incident.json` in its capture artifact directory
with:

- `signal`: `6`;
- `return_code`: the parsed `N`, or `null` when no valid final line exists;
- `reconstructed_code`: `N & 0xff`, or `null` when no valid final line exists;
- `leftover_backup_path`: the backup directory matching the child pid under its
  temporary directory, or `null` if no such directory remains.

The capture also prints one single-line message beginning with
`ORACLE_INCIDENT` containing the same fields. A missing, malformed, or
non-final `flush_and_exit` line does not reconstruct an exit code: the capture
writes the marker with null code fields, prints the `ORACLE_INCIDENT` line, and
fails loudly with an oracle-incident failure. No retry, skip, timeout change,
or suppression is allowed.

## Capture points

The shared detector lives in the parity harness and is applied at these Native
capture boundaries:

- `crates/ares-cli/tests/orca_parity/cli_no_check.rs::run`, used by the
  `partial_volume` and other direct CLI checks;
- `crates/ares-cli/tests/orca_parity/direct_stl_slice/positional.rs::compare`,
  used by direct multi-input placement checks;
- `crates/ares-cli/tests/orca_parity/runner/command.rs::run_recorded`, used by
  generic stage captures.

The generic stage runner reports an unreconstructable incident as its own
failure kind, and suite outcome classification maps that failure to
`ORACLE_INCIDENT`. Raw captured bytes and lifecycle status remain available in
the capture artifact directory.

## Checks

The harness tests must cover recorded incident byte streams and reject normal
nonzero exits, wrong signals, partial abort signatures, altered exception or
path text, embedded lines, and missing, malformed, or non-final flush lines.
They must also verify that unrelated stdout/stderr bytes survive filtering,
that the marker records signal, parsed return code, reconstructed code, and
leftover backup path, and that result reports and logs are not waived.
