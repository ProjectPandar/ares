# Skip fresh STL instances from the CLI

The top-level direct STL slice accepts `--skip-objects ID[,ID...]`.
The values form a signed integer vector. Repeated occurrences append.
Every fresh STL instance has loaded ID 0, including instances created from
cloned objects. A list containing 0 skips those instances. A list containing
only nonzero IDs leaves slicing unchanged.

## OrcaSlicer behavior

The source reference is OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
`src/libslic3r/PrintConfig.cpp:13084–13088` registers the vector and
`src/libslic3r/Config.cpp:1865–1898` parses repeated vector arguments.
`ModelInstance::loaded_id` starts at 0 (`src/libslic3r/Model.hpp:1435`).
`src/OrcaSlicer.cpp:1650–1656` builds the skip lookup.

The slice precheck first verifies that an instance is inside the build volume
(`OrcaSlicer.cpp:6558–6573`). It then compares each instance's loaded ID
against the lookup (`:6580–6589`). When skipping leaves no printable object,
`:6666–6674` reports the one-based plate index and exits with
`CLI_NO_SUITABLE_OBJECTS_AFTER_SKIP` (`src/libslic3r/Utils.hpp:81`). On Linux
the process exits 196 and writes only `result.json`. Its `return_code` is −60
and its `error_string` is `No printable objects to slice after skipping.`

## Ares integration

Parse the vector in `crates/ares-cli`. Pass the match for the fresh loaded
ID into the STL slice precheck. In `crates/ares-core/src/project_slice/state.rs`,
check the initial build-volume result before reporting that all fresh
instances were skipped. Use a distinct slicing error and the existing CLI
result writer. Saved-project IDs are covered by the saved-project selection
slice.

## Parity cases

Use one asymmetric STL on the centered Ender-3 bed with explicit presets and
`--arrange 0`. For both `--slice 0` and `--slice 1`, compare the complete
normalized output for the omission and unmatched ID 22 cases. Compare exit
status, output inventory, and the stable report fields for matching ID 0.
Run Native first in the official and seeded profiles.
