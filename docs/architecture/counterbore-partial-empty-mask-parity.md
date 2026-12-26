# Partial counterbore empty-mask preservation parity

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/PerimeterGenerator.cpp:2266–2320` (`PerimeterGenerator::process_no_bridge`, `chbBridges` / `partiallybridge` branch):
  - Computes `const ExPolygons remaining = diff_ex(last, unsupported_filtered, ApplySafetyOffset::Yes);` (`:2275`) without mutating `last`.
  - Derives the anchored partial-bridge mask `unsupported_filtered` against `remaining` (`:2277–2297`).
  - Updates `last` only when a non-empty bridgeable mask survives: `if (!unsupported_filtered.empty()) last = remaining;` (`:2300–2301`). When the mask is empty, `last` retains the original unsupported surface so downstream overhang walls and bridges are preserved.

## Ares destination boundary

- `crates/ares-core/src/project_slice/perimeters/classic/counterbore.rs` (`process_surface`, `ProcessCounterboreHoleBridging::PartiallyBridged` arm):
  - Compute `remaining = difference_ex_with_safety_offset(&last, &filtered)?` into a local binding instead of overwriting `last` unconditionally.
  - Pass `&remaining` to `partial_mask`, and assign `last = remaining` only when `!mask.is_empty()`.

## Included and deferred behavior

- Included: exact conditional `last = remaining` update in `PerimeterGenerator::process_no_bridge` for `counterbore_hole_bridging = partiallybridge` (shared by both classic and Arachne perimeter preludes).
- Deferred: no change to `SacrificialLayer` (`chbFilled`) or `partial_mask` geometry steps, which already match `PerimeterGenerator.cpp:2187–2297`. Existing Ares unconditional `last` overwrite is replaced directly by the upstream conditional update.

## Verification

Add CLI parity tests in `crates/ares-cli/tests/orca_parity/sweep_parity/counterbore_partial_empty_mask.rs` slicing `tests/parity/spiral-vase-narrow-layers/extruder_idler.obj` with `counterbore_hole_bridging = partiallybridge` under both `arachne` and `classic` wall generators. Verify RED before the fix and GREEN after the fix in both `official` and `seeded` Native 2.5.0 lanes.
