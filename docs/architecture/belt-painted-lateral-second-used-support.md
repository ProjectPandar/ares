# Belt painted Default support on lateral copies with a second used filament

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/project_slice/` unless stated otherwise.

## Public behavior and scope

A belt project with support enabled, `support_on_build_plate_only=1`,
TreeAuto `default` style, a painted support blocker, two lateral
placements, two configured filament slots, and a second filament
actually used by the object (`solid_infill_filament = 2`) must slice
through the CLI and emit the same complete G-code stream as Orca. The
idle-second-slot twin on the same painted lateral shape takes the same
admission arm and is covered as a second witness. The one-slot painted
lateral control and the single-placement painted second-used control
already slice byte-identically and stay regression controls. No other
generator code changes: painted lateral generation at one slot and
second-used tool ordering for this shape are already exercised, and
the second used filament does not change the painted support shape
(Native support-move count 126 in the one-slot, idle-slot, and
second-used cases; 63 for the single-placement control).

`placements_allowed` in `belt/painted_support.rs` is an Ares admission
shell with no upstream counterpart: upstream projects painted facets
and generates tree support per placement object without a slot-count
or used-filament condition, and the Rust predicate exists only to bound
the ported belt shapes. This slice narrows that shell with one lateral
arm for the measured shape only.

## Upstream boundary

The admitted shape runs through the per-placement painted tree support
path, which has no slot-count or used-filament condition:

- `PrintApply.cpp:1956-1959`: on a belt printer each instance is forced
  into its own PrintObject, so each lateral copy generates support
  independently.
- `PrintObject.cpp:5494-5519` (`project_and_append_custom_facets`):
  painted facets are projected per PrintObject with no filament-count
  or slot-count condition.
- `Support/TreeSupport.cpp:1174-1178`: enforcers and blockers are
  collected through that projection before tree generation.
- `Support/TreeSupport.cpp:1901-1910` (`TreeSupport::generate`):
  dispatch depends on `is_tree(support_type)` and the organic style
  only; `default` resolves to the organic generator (Rust
  `support_material/style.rs:17`), and no used-filament or slot-count
  condition appears before generation.
- GUI reachability: support type, support style, and
  support-on-build-plate-only are Support-tab options; painted support
  facets are ordinary saved paint state; `solid_infill_filament = 2`
  is an ordinary saved extruder selection; a second filament preset
  and two lateral instances are ordinary Plater state.

## Rust destination

- `belt/painted_support.rs` (`placements_allowed`): add one arm beside
  the existing automatic-Hybrid lateral arm admitting, for
  blocker-only paint, `(TreeAuto, Default)` with
  `support_on_build_plate_only`, the owner covering every placement,
  and a lateral placement frame. Every other condition stays
  unchanged: enforcer and mixed paint on this arm stay refused through
  the existing blocker-only state rule, `lateral_tree_layout` keeps its
  slot and first-filament bounds for landing layouts, and
  `admits_placements` in `belt.rs` keeps its `slots == 1` bound for
  NormalAuto and TreeAuto Hybrid/Organic/Slim.

## Remaining Ares admission conditions and deferred upstream paths

Each remaining condition stays only where the shape is unmeasured:

- Painted enforcer and mixed paint on lateral Default copies:
  deferred to `Support/TreeSupport.cpp:1275-1282` enforcer contact
  handling and `Support/SupportMaterial.cpp:1741-1762`.
- Painted TreeStrong and painted Hybrid lateral copies with a second
  used filament: deferred to the same per-placement facet projection
  in `PrintObject.cpp:5494-5519` and tree generation in
  `Support/TreeSupport.cpp:1901-1910`.
- `belt.rs` `slots == 1` bound for automatic normal styles and for
  TreeAuto Hybrid/Organic/Slim multi-placement support: deferred to
  `Support/SupportMaterial.cpp:2195-2202` generator dispatch per
  placement object.
- `belt/support_admission.rs` `lateral_tree_layout` slot and
  first-filament bounds: landing (not plate-only) Default/Organic/
  Hybrid lateral copies with a second used filament are deferred to
  the lateral tree generation path.
- Three or more configured slots on any arm: deferred to the same
  tree paths above.

## Verification

Focused parity tests on the tracked x30 shelf fixture: painted
Default plate-only lateral blocker copies with
`solid_infill_filament = 2` and with an idle second slot, each
requiring Native support motion on every copy (126 support moves per
case) and a complete ordered-stream match in both reference modes
(official and seeded). The one-slot painted lateral control and the
single-placement painted second-used control stay byte-identical, and
the belt test cohort runs in both modes against the base with no
pass-to-fail changes.
