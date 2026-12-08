# Cloning with smaller downloads

A full clone is about 57 MB packed; a clone of `main` is about 54 MB packed.

- `git clone --filter=blob:none https://github.com/ProjectPandar/ares.git`: use this partial clone when you need the repository history but want large file contents fetched on demand.
- `git clone --depth 1 https://github.com/ProjectPandar/ares.git`: use this shallow clone when you only need the latest snapshot and do not need history.

## Build and test setup

Install Python 3.12 and run `bash scripts/gen-fixtures` from the repository root
in each fresh clone or worktree. The command restores and verifies test fixtures
before `cargo build`, `cargo clippy --all-targets`, or `cargo nextest`.
See [generated test fixtures](../tests/fixtures/README.md) for missing-file errors.
