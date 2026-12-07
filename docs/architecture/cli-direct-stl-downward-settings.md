# Downward target load errors on direct STL

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) declares `downward_check` as a boolean defaulting to false and `downward_settings` as a list of paths in `src/libslic3r/PrintConfig.cpp:13108–13118`. With the action enabled, `src/OrcaSlicer.cpp:4726–4743` loads explicit target presets and reports load failures before applying model transforms and slicing. Disabling the action bypasses target loading even with an explicit path.

## CLI boundary

For a top-level direct STL slice with loaded presets, reuse `crates/ares-cli/src/downward.rs` and its saved-project target loader. The existing CLI family report supplies the error fields and stderr. Cover one STL and one explicit target path with `--slice 0`. The loader runs before slicing opens any G-code destination.

| Target input | Exit status | `return_code` | `error_string` |
| --- | --- | --- | --- |
| Missing file | 253 | -3 | `The input files to the slicer are not found.` |
| Malformed JSON | 251 | -5 | `The input preset file is invalid and can not be parsed.` |

Both failures write only `result.json` in the output directory with `plate_index` 0. Missing files print `operator(): can not find setting file: <path>` to stderr. Malformed JSON leaves stderr empty.

## Verification and exclusions

Use a synthetic STL and explicit machine, process, and filament presets. Exercise both load errors, omission, and `--downward-check=0` with a missing target. Run Native first in official and seeded profiles. Compare process exit, stderr, output inventory, and stable failure report fields. For the successful controls, compare the complete normalized G-code and normalized reports. Early Native errors can carry uninitialized timing values, which the comparison excludes.

The premise observed Native SIGSEGV (exit 139) with each of two valid system machine targets. That upstream crash is excluded. Valid-target parity, compatibility reporting, built-in target lookup, multiple targets, and multi-plate behavior are outside this slice. Successful loads leave slicing behavior unchanged. Saved-project behavior is covered by `cli-downward-machine-check.md`.
