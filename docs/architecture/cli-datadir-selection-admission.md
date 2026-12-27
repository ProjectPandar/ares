# CLI `--datadir` Input and Plate-Selection Admission

## Upstream Source Boundary
- `OrcaSlicer/src/OrcaSlicer.cpp:8237-8241` (`CLI::setup`): invokes `set_data_dir(m_config.opt_string("datadir"))` once for every CLI invocation regardless of input file count, geometry format (`.stl`, `.obj`, `.amf`, `.3mf`), `--assemble`, or `--slice <plate>` selection, failing only when a non-empty target path cannot be created.

## Rust Destination Boundary
- `crates/ares-cli/src/direct_stl/inputs.rs` (`slice_selection`): remove the temporary compatibility refusal that restricted `--datadir` on non-3MF `--slice` invocations to `--slice 0` with a single `.stl` input, while keeping `crate::data_dir::ensure(args.datadir.as_deref())` for directory creation and blocked-path reporting.

## Included and Deferred Behavior
- **Included:** Accepting `--datadir` across non-zero `--slice <n>` selections (including out-of-range plate indices), multi-STL inputs, `.obj`/`.amf` inputs, and `--assemble` invocations with explicit or user-inherited presets.
- **Deferred:** Moving `data_dir::ensure` ahead of `direct_stl::run` admission checks is not required for these routes and remains unchanged.
