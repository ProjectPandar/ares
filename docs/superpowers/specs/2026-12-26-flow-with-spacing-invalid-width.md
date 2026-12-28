# `Flow::with_spacing` Invalid Extrusion Width Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Flow.cpp:153-171` (`Flow::with_spacing`):
  - For non-bridge flows, `assert(m_width >= m_height)` is compiled out in release builds; `out.m_width += new_spacing - m_spacing; if (out.m_width < out.m_height) throw Slic3r::InvalidArgument(L("Invalid spacing supplied to Flow::with_spacing(), check your layer height and extrusion width."));` throws an `InvalidArgument` exception that CLI catches as `CLI_SLICING_ERROR` (`-100`, POSIX `156`), writing `result.json` (`return_code: -100`, `plate_index: 1`) and printing the diagnostic to stderr.
- `OrcaSlicer/src/libslic3r/Print.cpp:2597-2715` (`Print::validate`):
  - Does not reject `initial_layer_line_width < initial_layer_print_height` (or `line_width < layer_height` under `--no-check`), so configurations with narrow first-layer line width legitimately reach `Flow::with_spacing`.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/perimeters/flow/spacing.rs:17-37` (`with_spacing`):
  - Remove `debug_assert!(flow.width >= flow.height);` at line 22 so debug and test builds do not panic (`rc=101`) before line 24's runtime check returns `Err(SliceError::FlowSpacing(FlowSpacingError::InvalidSpacing))`, which already maps to `CLI_SLICING_ERROR` (`-100` / `156`), `result.json`, and the exact upstream stderr diagnostic.

## Included and Deferred Behavior

- **Included**:
  - Non-bridge `Flow::with_spacing` when input `flow.width < flow.height` (for example `initial_layer_line_width` of `"0.15"`, `"40%"`, or `"0.05"` with `initial_layer_print_height="0.2"`, with or without `--no-check`).
- **Deferred**:
  - Bridge-flow `with_spacing` and `Flow::with_cross_section` already have no panicking `debug_assert!` in `flow/spacing.rs`.
- **Compatibility Shells**:
  - None; `Flow::with_spacing` directly ports `Flow.cpp:153-171`.
