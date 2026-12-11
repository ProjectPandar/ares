# Belt painted support with a second used filament

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/project_slice/` unless stated otherwise.

## Public behavior and scope

A belt project with support enabled, one placement, two configured
filament slots, and a second filament actually used by the object
(`solid_infill_filament = 2` or `support_interface_filament = 2`) must
slice through the CLI and emit the same complete G-code stream as
Orca, for the measured painted shapes: TreeHybrid with a painted
blocker (`paint_supports = 8`) or enforcer (`4`) on the x30 shelf,
NormalAuto Grid with a painted blocker, and Normal Manual Grid with a
painted enforcer. The unpainted TreeHybrid landing with a second used
filament is included: the same layout predicate gates it, and the
measured Native output was accepted with tools 0 and 1. Idle
second-slot twins already slice byte-identically and stay regression
controls. The change is admission plus one role marking: with a
separate interface filament (`top_base` interface layers exist), the
tree generator marks every roof-first area as base support, matching
upstream. No other generator code changes.

## Upstream boundary

No upstream line on these paths requires the first filament to be the
only used one:

- `PrintApply.cpp:1956-1959`: on a belt printer each instance is forced
  into its own PrintObject, so painted facets are projected per
  placement object.
- `PrintObject.cpp:5496-5519` (`project_and_append_custom_facets`):
  painted enforcer/blocker facets are projected into layer slabs
  independently of filament usage.
- `Support/TreeSupport.cpp:1174-1178,1275-1282`: the tree generator
  slices enforcers and blockers and appends enforced overhangs with no
  used-filament condition.
- `Support/SupportMaterial.cpp:2197` admits the normal generator for
  automatic and manual modes; `:2244` selects the support filament
  from `support_interface_filament`, never from a first-filament
  predicate.
- GUI reachability: `src/slic3r/GUI/Tab.cpp:3306-3307,3324` exposes
  `support_type`, `support_style`, and `support_interface_filament`;
  `solid_infill_filament = 2` is an ordinary saved extruder selection,
  a second filament preset is ordinary Plater state, and support paint
  is saved `paint_supports` facet state.

## Rust destination

- `belt/painted_support.rs:72`: drop the
  `supported_used_filaments == [0]` conjunct from the painted-support
  admission condition. Every later arm (supported style, paint states,
  rotation, placements, brim) stays unchanged.
- `belt/support_admission.rs:28-29`: drop the `uses_first_filament`
  conjunct from `hybrid_single_landing`, keeping `placements == 1` and
  the two-slot bound. Both sites funnel to the `belt.rs` support
  refusal; no other admission site gates the measured shapes.
- `support_material/tree/non_organic/drawing/groups.rs`
  (`assign_interface`): mark `RoofFirst` groups as base whenever
  `top_base_layers > 0`, independently of the global roof counter.
  Upstream `Support/TreeSupport.cpp:2585` sets
  `interface_as_base = top_base_interface_layers > 0` for every
  `Roof1stLayer` area group; the Rust counter marking conflated
  roof-first groups with the first counted roof layer, which only
  diverges when the interface filament differs from the support
  filament (the `support_interface_filament = 2` witness).

## Remaining gates and their deferred upstream paths

Each remaining conjunct stays only where the arm is unmeasured:

- `support_admission.rs` `lateral_tree_layout` keeps `slots == 1` and
  `uses_first_filament`: multi-placement lateral TreeHybrid/Organic
  landing with a second used filament is deferred to
  `Support/TreeSupport.cpp` lateral placement generation and
  `PrintApply.cpp:1956-1959` per-instance PrintObjects.
- `hybrid_single_landing` keeps the `slots == 1 || slots == 2` bound:
  three or more configured slots are deferred to the same tree
  landing path above.
- `painted_support.rs` `placements_allowed` keeps painted
  multi-placement admission to automatic Grid distinct copies and
  automatic Hybrid lateral frames: deferred to
  `Support/SupportMaterial.cpp:1741-1762` enforcer contacts per
  placement and `Support/TreeSupport.cpp:1174-1178` facet projection
  per placement object.
- `painted_support.rs` rotation arms keep the X-axis fallthrough, the
  X/Y automatic Grid/Snug blocker-only arm, and the None/Z refusal:
  deferred to `PrintObject.cpp:5496-5519` projection in non-X slice
  frames and `Support/SupportMaterial.cpp:1589-1597` blocker
  subtraction.
- `painted_support.rs` paint-state arms keep refusing states beyond
  blocker/enforcer and the blocker-only fallback for other styles:
  deferred to `Support/SupportMaterial.cpp:1404-1425` annotation
  collection and `Support/TreeSupport.cpp:1254-1260` blocker
  subtraction.
- `painted_support.rs` `brim_allowed` keeps painted brim admission to
  the installed-support-fill arm: deferred to `BeltBrim.cpp:423-430`
  and `:561-595` support-fill clipping.
- `belt.rs` multi-placement support admission keeps its slot bound
  for automatic normal styles: deferred to
  `Support/SupportMaterial.cpp:2195-2202` generator dispatch per
  placement object.

## Verification

Focused parity tests on the tracked x30 shelf fixture (two configured
slots): TreeHybrid painted blocker with `solid_infill_filament = 2`
and with `support_interface_filament = 2`, TreeHybrid painted
enforcer with `solid_infill_filament = 2`, NormalAuto Grid painted
blocker with `solid_infill_filament = 2`, Normal Manual Grid painted
enforcer with `solid_infill_filament = 2`, and the unpainted TreeHybrid
landing at both second-used settings. Each case must exit
successfully in Native with support motion, and the complete Ares CLI
stream must match Native in both reference modes (official and
seeded). The idle-slot controls stay byte-identical, and the belt
test cohort runs in both modes against the base with no pass-to-fail
changes.
