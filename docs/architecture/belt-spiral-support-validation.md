# Belt spiral vase support validation

## Upstream boundary

The reference is OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `src/OrcaSlicer.cpp:4226` normalizes the merged FFF config with
  `normalize_fdm()`, then `:4277-4285` calls
  `m_print_config.validate(true)` before slicing. A non-empty result map is
  printed as `Param values in 3mf/config error: ` followed by one
  `key: message` line per entry in key order, reported as
  `CLI_INVALID_VALUES_IN_3MF` (`src/libslic3r/Utils.hpp:61`): process status
  238 on Unix, `result.json` `return_code: -18` and
  `error_string: "Invalid parameter value(s) included in the 3mf file."`.
- `src/libslic3r/PrintConfig.cpp:10677-10692`
  (`DynamicPrintConfig::validate(bool under_cli)`) builds a
  `FullPrintConfig` and calls `Slic3r::validate`.
- `src/libslic3r/PrintConfig.cpp:12554-12581` is the `--spiral-vase` block,
  gated by `cfg.spiral_mode && under_cli`. It inserts the first diagnostic per
  key for `wall_loops != 1`, `sparse_infill_density > 0`,
  `top_shell_layers > 0`, `enable_support`, and
  `enforce_support_layers > 0`, each with
  `Invalid value when spiral vase mode is enabled: <value>`.
- `src/libslic3r/Print.cpp:2144-2162` rejects a belt project's active brim
  when spiral vase is enabled and `:2324-2348` checks spiral copies and
  materials. `Print::validate` has no spiral-plus-support rejection.
- `PrintConfig.cpp:10376-10390` (`normalize_fdm`, called at
  `OrcaSlicer.cpp:4226`) forces one wall loop, zero top shells, and zero
  sparse infill density when spiral mode is on before the loaded validation
  above.

## Ares destination

- `crates/ares-core/src/options/validation/loaded.rs`
  (`ProjectSettingsRaw::loaded_range_options`): when
  `validate_loaded_config` is enabled, merge
  `validate_spiral_vase_cli_options()` after the filament flow-ratio check and
  before extrusion-width and generic range validation, matching the upstream
  order into the shared `BTreeMap`. The checker already exists in
  `crates/ares-core/src/options/validation/spiral_vase.rs`; the loaded path is
  normalized with `project_fdm_normalization::normalize_fdm` first.
- `crates/ares-core/src/project_slice/belt/admission.rs`: remove only the
  `enable_support` arm from the belt `spiral_mode` branch. Keep the active
  belt-brim diagnostic and `validate_spiral_copies` unchanged.

## Included behavior

- A belt project loaded with spiral vase mode, compatible spiral companions,
  and `enable_support` enabled is rejected at loaded-config validation with
  status 238, `return_code: -18`, the exact error string and stderr line
  `enable_support: Invalid value when spiral vase mode is enabled: 1`, no
  G-code, and no belt unsupported-feature refusal.
- The remaining spiral-vase loaded-config companions use the same existing
  checker and message format as the CLI setup path.

## Deferred behavior

- The non-CLI `validate(false)` path and GUI spiral-mode correction dialog are
  unchanged.
- Spiral-vase geometry, copy counting, mixed-material rejection, active-brim
  priority, and support generation are unchanged. Object-level support
  overrides outside the merged loaded print config are not part of this
  slice.
