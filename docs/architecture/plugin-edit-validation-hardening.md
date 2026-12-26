# Core plugin edit validation and atomic staging

This hardens untrusted structured-edit validation across the writable
`Slice`, `PrepareInfill`, and `Perimeters` pipeline hooks in `ares-core` under
[ARD-0112](ard-0112-plugin-host.md) decisions 1, 6, and 7 and
[docs/plugin-system.md](../plugin-system.md) (plugin modules are exempt from
the upstream rewrite gate; unattached exports remain byte-identical).

## Scope and destination

| Contract reference | Included hardening | Rust destination |
| --- | --- | --- |
| [docs/plugin-system.md](../plugin-system.md) (*"Reject invalid geometry... before publishing the edited result; do not reuse a partly edited result"*) | Validate every `SliceEdit` `ExPolygon` using the shared `validate_polygon` check, reject duplicate `(region, layer)` edits, stage all replacements before mutating `object.regions` (restoring prior surfaces if `make_slices` returns `Err`), and report a slice-step error for wrong `HookEdit` variants. | `crates/ares-core/src/project_slice/compensation/plugin.rs` |
| [docs/plugin-system.md](../plugin-system.md) | Share `validate_polygon` within `project_slice`, reject duplicate `(region, layer)` edits in `apply_edits`, stage all validated `PreparedFillEdit` replacements before mutating `object.records`, and report a prepare-infill-step error for wrong `HookEdit` variants. | `crates/ares-core/src/project_slice/prepare_infill/plugin.rs` |
| [plugin-p2-pos-perimeters.md](plugin-p2-pos-perimeters.md) (*"a non-finite/non-positive numeric value is rejected as an invalid edit"*); [plugin-perimeter-copy-planar-z.md](plugin-perimeter-copy-planar-z.md) | Reject `!z.is_finite() || z <= 0.0` in `edit_path` for both `PerimeterEdit::z` and `PerimeterCopy::z` as `PluginError::InvalidEdit` instead of letting non-positive Z reach G-code emission. | `crates/ares-core/src/project_slice/perimeter_plugin/edits.rs` |

## Invariants

- Empty, degenerate, reversed, or self-intersecting `ExPolygon` contours in
  `SliceEdit` return `SliceError::Plugin { step: Slice, error: PluginError::InvalidEdit(_) }`
  instead of panicking in `slice_ordering::order_expolygons`.
- Failed `Slice` or `PrepareInfill` edit responses never leave `object`
  partially mutated.
- Non-positive planar Z overrides (`z <= 0.0`) fail at the `Perimeters` hook
  boundary with `PluginError::InvalidEdit` rather than proceeding through later
  stages and failing as `SliceError::Slicing`.
- Deferred / untouched: `ExtrusionPath` non-empty polyline invariant (guaranteed
  by Classic/Arachne producers; XY points are read-only), `ordinary_volume`
  validation rules in `perimeter_plugin/edits.rs`, and unattached slicing paths.

## Verification

1. Add failing-first public API tests in `crates/ares-core/tests/plugin_edit_boundaries.rs`
   covering empty/degenerate `SliceEdit` polygons, duplicate `(region, layer)`
   edits and wrong-variant error messages at `Slice` and `PrepareInfill`, and
   non-positive `z` (`0.0`, `-5.0`) on `PerimeterEdit` and `PerimeterCopy`.
2. Apply the fixes and verify RED -> GREEN alongside all existing `ares-core`
   `plugin_*` tests.
