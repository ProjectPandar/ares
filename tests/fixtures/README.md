# Generated test fixtures

From the root of each fresh worktree, run `bash scripts/gen-fixtures` with
Python 3.12 before `cargo build`, `cargo clippy --all-targets`, `cargo nextest`,
or a web build. The command creates `.generated-fixtures/` and verifies the
archives against `tests/fixtures/generated-fixtures.sha256`.

The generator uses `python3` by default. If that is not Python 3.12, run
`ARES_FIXTURE_PYTHON=/path/to/python3.12 bash scripts/gen-fixtures`. CI sets
this variable for fixture checks and builds that invoke the generator, without
changing the default Python used by the rest of the job.

If Rust reports an `include_bytes!` error for a path under `.generated-fixtures/`,
run the command from the worktree root. If the verifier reports a stale or
incomplete output tree, remove the generated `.generated-fixtures/` directory
and rerun the command.
