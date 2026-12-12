# Belt multi-placement Auto brim

## Decision

Admit the measured two-placement belt Auto brim configuration that Native
slices successfully. Reuse the existing Ares belt brim generator and compare
its complete output against Native before widening the admission boundary
further.

The selected witness uses the existing project
`tests/parity/belt-placement/across.3mf` with two lateral placements of one
ordinary model. The process configuration is Auto brim with 4 mm width and
two configured filament slots while only slot 0 is used. Support, raft,
draft shield, purge, vase mode, and custom layer events remain disabled.

On current main the shape is pinned in the opposite direction by
`additional_styles_reject_an_idle_second_slot`
(`belt_print/brim/placement_styles.rs`), which asserts Ares refuses it. The
tests commit replaces that refusal test with parity witnesses for the same
input; the refusal test is not deleted separately.

## Native source boundary

Pinned Native OrcaSlicer is `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

Native validates belt brim settings in `src/libslic3r/Print.cpp:2153–2199`.
Native's belt brim implementation in `src/libslic3r/BeltBrim.cpp:438–448`
(`make_belt_brim`) builds the brim for each print object, maps the belt
footprint into the flattened frame, clips against the object's layers and
installed support geometry, and emits the resulting bands. Auto, Mouse ear,
and Painted belt brims collapse to the outer-brim geometry at
`BeltBrim.cpp:507–512` (`btAutoBrim` is in the outer set).

The GUI exposes brim type through `src/slic3r/GUI/Tab.cpp:3443`. The second
configured filament slot is reachable through the filament inventory
controls (`Sidebar::add_filament`, `src/slic3r/GUI/Plater.cpp:5826`).

## Ares boundary

Ares rejects the selected project in `admit()`
(`crates/ares-core/src/project_slice/belt.rs:40–245`): with more than one
placement and no support brim it requires
`belt/brim/mod.rs::admits_placements` (call at `belt.rs:229`, refusal at
`belt.rs:231`). The selected configuration has two configured slots but only
one used slot, so `two_slot_outer_brim` (`belt.rs:223–226`, which requires
two used filaments) is false, and the `slots > 1` arm of `admits_placements`
(`belt/brim/mod.rs:89–96`) returns false before the per-object checks.

The existing belt brim generator (`BeltBrimPlan::generate`,
`belt/brim/mod.rs:44–55`, plus `belt/brim/geometry.rs`) already produces one
plan per traversal object and implements the flattened-frame region and band
geometry. The parity witnesses determine whether this generator covers the
Native multi-placement case without a generator change. Admission code moves
to a `belt/admission.rs` submodule so `belt.rs` stays within the size limit;
the move changes no behaviour.

## Witnesses

- `placement_styles.rs`: the former refusal input (Auto brim width 4, two
  lateral placements, second configured slot idle) slices through CLI and
  matches Native whole-stream, with the same per-copy brim move counts as
  the one-slot control.
- `brim/multi_placement.rs`: the same shape through CLI and the public Rust
  API with complete ordered-byte comparison, plus the one-configured-slot
  control. Native runs before Ares in each lane.

## Scope

This slice changes only the admission boundary required by the measured
Native-admitted witness: two placements, two configured slots, one used
slot, Auto brim on every object, no purge, no enforced support layers. It
does not change support-brim admission, support generation, other brim
styles, filament routing, purge behaviour, placements, object geometry, or
belt rotation.

If removing the admission refusal produces a whole-stream mismatch, stop and
localize the first generator difference before extending scope.
