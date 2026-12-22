# CLI transform flags in Native 2.5.0

This specification records which of the nine CLI transform flags Native OrcaSlicer
actually parses and executes. The source boundary is OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

- `CLITransformConfigDef` (`src/libslic3r/PrintConfig.cpp:12896-12926`) comments out
  `align_xy`, `cut`, `cut_grid`, `cut_x`, and `cut_y`, so `read_cli` never registers
  these options.
- `CLITransformConfigDef` comments out `copy` (`src/libslic3r/PrintConfig.cpp:12951-12955`)
  and registers only `arrange`, `repetitions`, `ensure_on_bed`, `assemble`, and
  `convert_unit` as transform options.
- `CLIActionsConfigDef` comments out `export_obj` (`src/libslic3r/PrintConfig.cpp:12712-12717`)
  and `export_amf` (`src/libslic3r/PrintConfig.cpp:12750-12755`), so neither action
  reaches `OrcaSlicer.cpp` option handling.
- The transform loop in `src/OrcaSlicer.cpp` still contains dead or unreachable
  branches: `copy` at `5014-5023`, `align_xy` at `5044-5050`, `cut`/`cut_x`/`cut_y`
  at `5164-5210` (printing `Cut operation is not supported yet` and returning
  `CLI_INVALID_PARAMS`), `cut_grid` inside `#if 0` at `5212-5236`, and the action
  branches `export_obj` at `6413-6419` and commented `export_amf` at `6420-6422`.
  Because the corresponding config definitions are not registered, CLI parsing
  rejects each flag before these branches can run.
- Direct runs of Native 2.5.0 with `--cut`, `--cut-x`, `--cut-y`, `--cut-grid`,
  `--align-xy`, `--copy`, `--scale-to-fit`, `--export-obj`, and `--export-amf`
  all exit with status 254, write the full help to stdout, and write
  `Invalid option --<flag>`, a blank line, and `setup params error` to stderr.
  `--scale-to-fit` is likewise absent from `CLITransformConfigDef`.

## Rust destination

`crates/ares-cli/src/args/parse_errors.rs` already formats unknown options with
the same stderr text, blank line, `setup params error`, and help output, returning
exit status 254. No CLI option or argv handling is added for the nine transform
flags because Native does not accept them.

`crates/ares-cli/tests/orca_parity/cli_unknown_option.rs` gains
`native_transform_flags_are_unknown_options`, which runs each flag with a typical
argument list against both Native and Ares, then compares exit status, stdout,
stderr, and the unchanged working-directory file set.

## Included scope

- Unknown-option parity coverage for all nine CLI transform flag spellings.
- The audit record above for why no CLI argv is implemented.

## Deferred scope

- Implementing those transformations as CLI arguments.
- GUI and model operations for cut, split, arrange, and alignment; those remain in
  their dedicated plater modules and specifications.
