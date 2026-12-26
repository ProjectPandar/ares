# Standalone `--orient` with `--info`

## Scope

Allow `--orient <0|1>` to run with standalone `--info` on both STL inputs and
3MF projects without requiring an export or `--slice` action, matching upstream
CLI option admission and printing the tested orientations before the oriented
model info.

## Upstream contract (v2.5.0)

- `OrcaSlicer.cpp:8206` (`CLI::setup` -> `DynamicConfig::read_cli`) parses
  `--orient` and `--info` into `m_config` with no cross-flag requirement
  between `--orient` and `--export-*` or `--slice`.
- `OrcaSlicer.cpp:4973-5016` marks each `ModelObject` in
  `orients_requirement[o->id().id]` during the pre-process pass.
- `OrcaSlicer.cpp:5270-5288` calls `orientation::orient(o)` on all flagged
  objects immediately after pre-processing, printing the tested orientation
  cost table and chosen `best:` index (`Orient.cpp:153-203`).
- `OrcaSlicer.cpp:6335-6341` runs the `--info` action (`add_default_instances`,
  `print_info`) on the already-oriented `m_models`.

## Ares destination

- `crates/ares-cli/src/args/saved_transform.rs`: exempt `args.info` in the
  `args.orient.is_some()` route guard inside `resolve_route` so standalone
  `--orient <0|1> --info` reaches the existing orientation-aware STL and 3MF
  info paths.

## Deferred

- Changes to `crates/ares-cli/src/cli_info.rs` object-id rendering.
- Other non-`--info` action admissions with `--orient`.

## Verification

Native-backed parity tests in both lanes compare exit status, full stdout
(orientation table followed by oriented model info), stderr, and output files
for `--orient 1 --info` on an STL with presets and a saved 3MF project.
