# Belt manual support without painted facets

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/project_slice/` unless stated otherwise.

## Public behavior and scope

A belt project with `enable_support = true`, `support_type = normal(manual)`,
style Default, Grid or Snug, one configured filament slot, no painted support
facets and no support annotation volumes, with one or more placements, must
slice through the CLI and emit the same complete G-code stream as Orca.
Manual support without painted enforcers generates no support layers, so
the emitted stream is the ordinary model stream; the change is admission
only and no support generator code changes.

Included: unpainted Normal Manual Default/Grid/Snug at multiple placements
(the `across.3mf` two-copy and `along.3mf` along-belt fixtures) and, through
the same painted-support admission arm, at a single placement. The
single-placement case needs no separate code path: `belt.rs` only applies
the placements arm when placements exceed one, and the empty-paint arm in
`painted_support.rs` is the only other gate. Both are stated here so the
tests cover all four combinations (two fixtures multi-placement, single
placement via the cube fixture).

Deferred: painted manual support (enforcer/blocker facet projection),
manual support with more than one configured slot, manual support combined
with an active belt brim or raft, and TreeStrong with
`support_on_build_plate_only = 0` (measured separately).

## Upstream boundary

- `PrintObject.cpp:5090-5127` dispatches normal support per object through
  `PrintObjectSupportMaterial` for both automatic and manual modes, with no
  placement-count restriction. `PrintApply.cpp:193-218,1945-1959` separates
  belt copies into individual objects before support generation.
- `Support/SupportMaterial.cpp:2197` admits `stNormal` (manual) at the
  normal-support gate next to `stNormalAuto`.
- `Support/SupportMaterial.cpp:1465,1663` derives contacts from annotations
  when the type is not automatic (`auto_normal_support`); with no painted
  facets there are no contacts and no support layers are installed.
- GUI reachability: `src/slic3r/GUI/Tab.cpp:3306` exposes `support_type`;
  `:3590-3595` selects the normal style set (Default/Grid/Snug).

## Rust destination

- `belt.rs:146-161`: add one `NormalManual` arm (Default/Grid/Snug) to the
  `admits_placements` match, gated on one configured slot, mirroring the
  existing `NormalAuto` arm.
- `belt/painted_support.rs:29-33`: the empty-paint arm admits manual
  Default/Grid/Snug with one configured slot instead of refusing all manual
  modes. Painted manual support keeps its existing admission path.

No other admission site checks the manual type for this configuration:
`admits_support_style` is skipped for `NormalManual` in `belt.rs`, and the
volume checks treat unannotated single-volume objects as ordinary.

## Verification

Focused parity tests construct inputs from the tracked belt fixtures with
the existing `fixture_on` helper (axis X, 45 degrees, cantilever mesh,
single slot, no brim), varying only type and style. Each case must exit
successfully in Native, contain no support-role extrusions in Native, and
match the complete Ares CLI stream against Native in both reference modes:
manual Default/Grid/Snug on `across.3mf`, manual Default/Snug on
`along.3mf`, and manual Default/Grid/Snug at a single placement. The
automatic Grid and support-disabled controls on the same fixtures stay
byte-identical. The full belt test cohort runs in both modes against the
base with no changed outcomes.
