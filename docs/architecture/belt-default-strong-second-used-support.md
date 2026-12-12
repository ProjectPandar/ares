# Belt tree support on lateral copies with a second used filament

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/project_slice/` unless stated otherwise.

## Public behavior and scope

A belt project with support enabled, `support_on_build_plate_only=1`,
TreeAuto `default` or `tree_strong` style, two lateral placements, two
configured filament slots, and a second filament actually used by the
object (`solid_infill_filament = 2`) must slice through the CLI and emit
the same complete G-code stream as Orca. The idle-second-slot twins
already slice byte-identically and stay regression controls. No other
generator code changes: support generation for this shape is already
exercised at one used filament, and second-filament tool ordering on
belts is already exercised by the accepted single-placement slices.

`admits_placements` in `belt.rs` is an Ares admission shell with no
upstream counterpart: upstream admits every placement object the tree
generator can slice, and the Rust predicate exists only to bound the
ported belt shapes. This slice narrows that shell by dropping the
used-filament-count conjunct for the Default/TreeStrong arm only.

## Upstream boundary

No upstream line on these paths requires a single used filament for
multi-placement tree support:

- `PrintApply.cpp:1958-1959`: on a belt printer each instance is forced
  into its own PrintObject, so each lateral copy generates support
  independently.
- `Support/TreeSupport.cpp:1901-1910` (`TreeSupport::generate`):
  dispatch depends on `is_tree(support_type)` and the organic style
  only; no used-filament or slot-count condition appears before
  generation for either the organic (Default) or non-organic
  (TreeStrong) path.
- GUI reachability: `src/slic3r/GUI/Tab.cpp:3306,3312,3324` exposes
  `support_type`, `support_style`, and `support_on_build_plate_only`;
  `solid_infill_filament = 2` is an ordinary saved extruder selection,
  a second filament preset is ordinary Plater state, and two lateral
  instances are ordinary Plater state.

## Rust destination

- `belt.rs:146-150` (`admits_placements`): drop the
  `supported_used_filaments.len() == 1` conjunct from the
  `(TreeAuto, Default | TreeStrong)` arm, leaving the arm admitted.
  Every other arm stays unchanged: NormalManual multi-placement, the
  `slots == 1` bound for NormalAuto and TreeAuto
  Hybrid/Organic/Slim, and the fallthrough refusal. The
  `support_interface_filament` selector is counted in the same usage
  vector, so dropping the conjunct also admits the measured
  interface-selector arm on this shape; the two measured witnesses
  below use `solid_infill_filament` because Native actually extrudes
  the second tool there.

## Remaining Ares admission conditions and deferred upstream paths

Each remaining condition stays only where the shape is unmeasured:

- `belt.rs` `slots == 1` bound for automatic normal styles and for
  TreeAuto Hybrid/Organic/Slim multi-placement support: deferred to
  `Support/SupportMaterial.cpp:2195-2202` generator dispatch per
  placement object and the tree lateral placement generation in
  `Support/TreeSupport.cpp`.
- `belt/support_admission.rs` `lateral_tree_layout` keeps
  `slots == 1` and the first-filament condition: landing
  (not plate-only) Default/Organic/Hybrid lateral copies with a
  second used filament are deferred to the same lateral tree
  generation path.
- `belt/support_admission.rs` `hybrid_single_landing` keeps the
  `slots == 1 || slots == 2` bound: three or more configured slots
  are deferred to the tree landing path above.
- `belt/painted_support.rs` `placements_allowed` keeps painted
  multi-placement admission to automatic Grid distinct copies and
  automatic Hybrid lateral frames: painted lateral Default/TreeStrong
  with a second used filament is deferred to
  `PrintObject.cpp:5496-5519` facet projection per placement object
  and `Support/SupportMaterial.cpp:1741-1762` enforcer contacts.

## Verification

Focused parity tests on the tracked x30 shelf fixture (two lateral
copies, two configured slots, plate-only): Default with
`solid_infill_filament = 2` and TreeStrong with
`solid_infill_filament = 2`. Each case must exit successfully in
Native with support motion on each copy, and the complete Ares CLI
stream must match Native in both reference modes (official and
seeded). The idle-slot and single-slot controls stay byte-identical,
and the belt test cohort runs in both modes against the base with no
pass-to-fail changes.
