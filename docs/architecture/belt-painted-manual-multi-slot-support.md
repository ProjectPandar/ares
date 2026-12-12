# Belt painted manual support with more than one configured filament slot

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/project_slice/` unless stated otherwise.

## Public behavior and scope

A belt project with `enable_support = true`, `support_type = normal(manual)`,
style Grid or Snug, painted support enforcers, a single placement, and more
than one configured filament slot (the object using only the first slot)
must slice through the CLI and emit the same complete G-code stream as
Orca. The change is admission only: it removes the configured-slot-count
half of the painted-support admission gate and keeps the used-filament,
style, rotation, placement, and paint-state arms exactly as they are. No
support generator code changes.

Included: the measured painted manual shapes — manual Snug and manual Grid
with a painted enforcer (`paint_supports = 4` on the underside facet
`v1="4" v2="5" v3="11"`), one placement on `across.3mf`, two configured
slots with the object on the first slot. The one-slot twins already slice
byte-identically and stay the regression controls.

Deferred: painted manual support with multiple placements, NormalAuto with
more than one configured slot at multiple placements (support is actually
generated there; measured separately), painted tree/auto styles with more
than one configured slot, a painted object assigned to a slot other than
the first (kept gated by the used-filament arm), and three or more
configured slots for painted support.

## Upstream boundary

The configured-slot-count half of the Rust gate is Ares-only: no upstream
line on this path reads the number of configured filament slots.

- `PrintApply.cpp:1958-1959`: on a belt printer each instance is forced
  into its own PrintObject (`belt_force_separate`), so painted facets are
  projected per placement object.
- `PrintObject.cpp:5088` `_generate_support_material()` dispatches normal
  support per object through `PrintObjectSupportMaterial` for both
  automatic and manual modes, with no configured-slot restriction.
- `Support/SupportMaterial.cpp:2197` admits `stNormal` (manual) at the
  normal-support gate next to `stNormalAuto`.
- `Support/SupportMaterial.cpp:1465,1663` sets
  `auto_normal_support = (support_type == stNormalAuto)`; for manual mode
  the contact polygons come from the projected painted enforcers
  (`SupportMaterial.cpp:1741-1762`, enforcer polygons intersected with the
  overhangs), projected per object in `PrintObject.cpp:5494-5519`.
- Support extrusion filament selection (`SupportMaterial.cpp:2244`) reads
  the `support_interface_filament` setting, not the configured slot count;
  in the witnesses Native emits tool 0 only. Nothing in this path branches
  on how many filament presets the project configures, which is why the
  slot-count condition has no upstream counterpart.
- GUI reachability: `src/slic3r/GUI/Tab.cpp:3305-3307` exposes
  `support_type` and `support_style`; selecting a second filament preset
  and support paint (saved as `paint_supports` facet state) are ordinary
  saved project values.

## Rust destination

- `belt/painted_support.rs:72-75`: drop only the
  `resolved.logical_filament_count != 1` conjunct from the painted-support
  admission condition. The `supported_used_filaments == [0]` arm, the
  `supported_style` match, and every later arm (paint states, rotation,
  placements, brim) stay byte-for-byte unchanged.

No other admission site gates this configuration on the configured slot
count for single-placement painted manual support:
`belt.rs:167` (`multi_placement_support`) fires only at more than one
placement, and the multi-filament admission for single-nozzle projects
already accepts these slot counts.

## Verification

Focused parity tests build on the existing helpers (`single_placement`
fixture on `across.3mf`, axis X 45 degrees, cantilever mesh, no brim;
`paint_snug` enforcer paint; single-element `filament_*` arrays replicated
to two slots as the existing belt multi-filament tests do). Each case must
exit successfully in Native, produce painted-enforcer support extrusions
in Native, and match the complete Ares CLI stream against Native in both
reference modes (official and seeded). The one-slot painted manual
controls stay byte-identical, and the full belt test cohort
(`belt_print::*` plus `belt_frame_tilt_decouple::*`) runs in both modes
against the base with no pass-to-fail changes.
