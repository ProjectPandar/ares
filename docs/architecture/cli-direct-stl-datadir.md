# Set up the data directory for direct STL slicing

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) defines `--datadir` as a string-valued miscellaneous option in `src/libslic3r/PrintConfig.cpp:13142–13144`. `CLI::setup` calls `set_data_dir` and rejects a nonempty path that still does not exist (`src/OrcaSlicer.cpp:8237–8241`). `Slic3r::set_data_dir` stores the path and creates missing directories recursively (`src/libslic3r/utils.cpp:358–374`). This is setup rather than an action, so moving it across `--slice` does not change its effect. On failure, `CLI::run` prints `setup params error` and returns `CLI_INVALID_PARAMS` before the output report path is active (`src/OrcaSlicer.cpp:1329–1333`).

## Filesystem effects

For one direct STL with `--slice 0`, explicit flattened machine/process and filament presets, and default logging, both Native references leave the following complete trees at the supplied `--datadir data/nested` path. `data` is relative to the working directory.

| Starting state | Tree after the command |
|---|---|
| Neither component exists | `data/` → `nested/` (empty) |
| The directory exists with a fixture file | `data/` → `nested/` → `sentinel` (unchanged) |
| `data` is a regular file | `data` (unchanged regular file); `nested` is not created |
| Option omitted | No `data` path |

No `log/`, `system/`, `user/`, app config, or other files are created inside the directory in these cases. Do not generate them. GUI initialization is a separate branch (`src/OrcaSlicer.cpp:1469–1518`), and the measured explicit preset inputs do not rely on user preset or AppConfig resolution (`:2084–2123`). Such initialization and any of its corresponding directory or file writes are outside this scope. The G-code and `result.json` are written to `--outputdir`, not to `--datadir`.

## Rust scope

Port the setup for a nonempty `--datadir` in the top-level single-STL `--slice 0` route with explicit preset lists. `crates/ares-cli/src/direct_stl/inputs.rs::slice_selection` already owns the route's rejection and is reached before the STL is read. Keep the filesystem handling there and keep `ares-core` I/O-free. On a missing path, create its parents. Do not alter an existing path. When creation is blocked, report `Could not create data directory: <path>` followed by `setup params error`, return `-2` (Linux exit `254`), and leave no slicing artifacts or `result.json`. This is the same setup failure shape as the saved-project adapter in `crates/ares-cli/src/direct_project.rs::run`; do not change that adapter.

Defer empty argv parsing, saved projects, archives, other input shapes/selectors, user preset discovery, and precedence between multiple simultaneous errors.

## Public CLI verification

In both official and seeded Native comparisons, use identical argv with one synthetic STL, flattened presets, and an isolated working directory. Verify the new, existing, blocked, and omitted cases with the exact relative tree above, including entry names and types. Do not compare timestamps or log contents. Run the new and blocked paths before and after `--slice`. Successful commands publish G-code and `result.json`; compare the entire G-code with the existing banner normalization and the entire report with only elapsed-time normalization. For the blocked case compare process exit, setup diagnostics, no output artifacts, and the preserved file. Retain a passing explicit scale control.
