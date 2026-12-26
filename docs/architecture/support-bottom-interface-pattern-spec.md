# Spec: Bottom-only support interface fill pattern, flow, and base-interface density

Upstream boundary:
- `OrcaSlicer/src/libslic3r/Support/SupportParameters.hpp:88-91` — `SupportParameters::SupportParameters` only replaces `support_material_interface_flow` with `support_material_flow` when both `num_top_interface_layers == 0` and `num_bottom_interface_layers == 0`.
- `OrcaSlicer/src/libslic3r/Support/SupportParameters.hpp:147-162` — `SupportParameters::SupportParameters` computes `contact_interface_density` and `zero_gap_contact_interface` from bottom interface parameters whenever `num_top_interface_layers == 0`, then derives `contact_fill_pattern` from those values.
- `OrcaSlicer/src/libslic3r/Support/SupportCommon.cpp:1705-1715,1908,1916` — `generate_toolpaths` computes `base_interface_density = top_interfaces_enabled || !bottom_interfaces_enabled ? top_interface_density : bottom_interface_density`, using it for `filler_base_interface` pattern selection (`> 0.95 || with_sheath ? ipRectilinear : ipSupportBase`), `link_max_length`, and `fill_expolygons_generate_paths` density.

## Cause

When `support_interface_top_layers == 0` and `support_interface_bottom_layers > 0`:

1. `crates/ares-core/src/project_slice/support_material/toolpath_parameters.rs` (`ToolpathParameters::new`):
   - Overwrites `interface_flow` with `base_flow` whenever `support_interface_top_layers == 0`, even when bottom interface layers are enabled.
   - Checks only `slicing.zero_gap_interface_top` for `support_interface_pattern = auto` -> `Concentric`, missing `slicing.zero_gap_interface_bottom`.
   - Falls back to `interface_fill_pattern` (`top_interface_density > 0.95`, which was replaced with `support_density` when `support_interface_top_layers == 0`) instead of `contact_interface_density > 0.95`.
2. `crates/ares-core/src/project_slice/support_material/toolpath_cache/interfaces.rs` (`LayerCache::fill_grid_interfaces`):
   - Uses `parameters.top_interface_density` unconditionally for `base_interface` fill density and pattern selection (`Rectilinear` vs `SupportBase`) instead of `base_interface_density`.

## Destination

- `crates/ares-core/src/project_slice/support_material/toolpath_parameters.rs`
- `crates/ares-core/src/project_slice/support_material/toolpath_cache/interfaces.rs`
- `crates/ares-cli/tests/orca_parity/support_bottom_interface_pattern.rs` (registered in `crates/ares-cli/tests/orca_parity/case_support/extra.rs`)

## Included

- Resolve `num_top_interface_layers` and `num_bottom_interface_layers` (including negative `support_interface_bottom_layers` inheriting top count, per `SupportParameters.hpp:21-26,47-48`) in `ToolpathParameters::new`.
- Keep `interface_flow` when `num_bottom_interface_layers > 0` (`SupportParameters.hpp:88-91`).
- Select `contact_fill_pattern` using `contact_interface_density` and `zero_gap_contact_interface` (`SupportParameters.hpp:147-162`).
- Select `base_interface_density` and `base_interface` fill pattern in `LayerCache::fill_grid_interfaces` (`SupportCommon.cpp:1705-1715,1908,1916`).
- Full-stream Native vs public API vs CLI parity tests covering `auto` zero-gap bottom contact (`grid`, `snug`, and raft), `auto`/`rectilinear` dense `support_bottom_interface_spacing = 0`, single-extruder soluble `base_interface` with bottom-only interfaces, and a `top > 0` control.

## Deferred

- Tree and organic support toolpath modules (`TreeSupport.cpp` / `tree/*`).
- Multi-extruder support/interface nozzle-pair routing.

## Exit criteria

- RED test commit fails against both `official` and `seeded` Native 2.5.0 before the fix commit.
- GREEN fix commit passes all new tests and normal-support/raft neighbour tests in both `official` and `seeded` lanes.
- `cargo fmt --all -- --check`, all 4 Tier-1 `cargo clippy -- -D warnings` targets, `hk` pre-push hooks, `<= 400` LOC per `.rs` file, and zero new lint suppressions.
