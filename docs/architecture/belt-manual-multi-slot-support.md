# Belt manual support with more than one configured filament slot

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/project_slice/` unless stated otherwise.

## Public behavior and scope

A belt project with `enable_support = true`, `support_type = normal(manual)`,
style Default, Grid or Snug, no painted support facets and no support
annotation volumes, more than one configured filament slot, and multiple
placements must slice through the CLI and emit the same complete G-code
stream as Orca. Manual support without painted enforcers generates no
support layers regardless of the configured slot count, so the emitted
stream is the ordinary model stream (with the configured filaments); the
change is admission only and no support generator code changes.

Included: the measured unpainted Normal Manual shapes at multiple
placements — Default/Grid/Snug with two configured slots on `across.3mf`
(object on the first slot), Default with the object on the second slot,
Default with three configured slots, Default with both slots used
(`internal_solid_filament_id = 2`), Default on `along.3mf`, and Default
with the belt purge tower option enabled (one used filament, so no tower
is generated). Through the same empty-paint admission arm, a single
placement with more than one configured slot is admitted as well; it
needs no separate code path, exactly as in the one-slot slice.

Deferred: painted manual support (enforcer/blocker facet projection),
NormalAuto with more than one configured slot at multiple placements
(support is actually generated there), TreeStrong with
`support_on_build_plate_only = 0`, belt purge tower generation with more
than one used filament, and manual support with an active brim or
multipart volumes at more than one slot.

## Upstream boundary

- `PrintObject.cpp:5088-5127` dispatches normal support per object through
  `PrintObjectSupportMaterial` for both automatic and manual modes, with no
  placement-count or configured-slot restriction.
- `Support/SupportMaterial.cpp:2197` admits `stNormal` (manual) at the
  normal-support gate next to `stNormalAuto`.
- `Support/SupportMaterial.cpp:1465,1663` sets
  `auto_normal_support = (support_type == stNormalAuto)`. For manual mode
  the contact polygons come only from projected enforcers
  (`SupportMaterial.cpp:1741-1762`); with no painted facets there are no
  contacts and no support layers are installed. Nothing in this path reads
  the configured filament slot count, which is why unpainted manual support
  emits nothing at any slot count.
- GUI reachability: `src/slic3r/GUI/Tab.cpp:3306` exposes `support_type`;
  `:3590-3595` selects the normal style set (Default/Grid/Snug). Selecting
  a second filament preset and assigning it to an object
  (`extruder = 2` in the saved model settings, or a solid-infill filament
  id) are ordinary saved project values.

## Rust destination

- `belt.rs:151-163`: split the `NormalManual` Default/Grid/Snug arm out of
  the shared `slots == 1` arm in `admits_placements` so manual styles admit
  any configured slot count. The `NormalAuto` and tree arms keep their
  existing slot conditions.
- `belt/painted_support.rs:31-40`: the empty-paint arm admits manual
  Default/Grid/Snug regardless of `logical_filament_count`. Painted manual
  support keeps its existing admission path.

No other admission site gates this configuration on the slot count:
`admits_support_style` is skipped for `NormalManual` in `belt.rs`, the
multi-filament admission for single-nozzle projects already accepts these
slot counts, and the volume checks treat unannotated single-volume objects
as ordinary.

## Verification

Focused parity tests build on the existing `fixture_on` helper (axis X, 45
degrees, cantilever mesh, no brim) and replicate the single-element
`filament_*` config arrays to the configured slot count, as the existing
belt multi-filament tests do. Each case must exit successfully in Native,
contain no support-role extrusions in Native, and match the complete Ares
CLI stream against Native in both reference modes. The one-slot manual
controls and the two-slot support-disabled control stay byte-identical,
and the full belt test cohort runs in both modes against the base with no
pass-to-fail changes.
