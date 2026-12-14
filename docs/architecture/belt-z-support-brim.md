# Belt support with brim on the z rotation axis

## Boundary

Upstream: `Print.cpp:857-868` (`Print::has_tilted_belt`),
`PrintObject.cpp:1369-1391` (`PrintObject::has_belt_brim`),
`Print.cpp:2177-2183` (non-tilted brim warning in `Print::validate`),
`BeltBrim.cpp:438-443` (`make_belt_brim` early return).

Rust destination: `crates/ares-core/src/project_slice/belt/admission.rs`
(support refusal) and `crates/ares-core/src/project_slice/belt/brim/mod.rs`
(`admits_placements`), with parity witnesses under
`crates/ares-cli/tests/orca_parity/belt_print/normal_support/brim/`.

## Included behaviour

Upstream admits support with a brim setting on any belt rotation axis:
withholding the brim on a non-tilted belt is a warning, not an error,
and `make_belt_brim` is a no-op without a tilted floor. Ares currently
refuses the whole slice in two places, so this slice narrows both
admission terms to tilted (X/Y) belts only:

- The support refusal's brim clause refuses support with an enabled
  brim only when the belt is tilted and the slice is outside the
  support-brim shape.
- The `admits_placements` support early-return applies only on a
  tilted belt in the one-slot arm; the two-slot arms are unchanged.

No generation change: with admission relaxed, Ares already matches
Native byte-for-byte on the z-axis witnesses (measured in the premise
at `inbox/w8-belt-r7-premise.md`: Native emits no brim or support
sections on z, because ordinary support does not touch the flat
floor contact either).

## Deferred behaviour

- Support with brim on tilted belts outside the support-brim shape
  (distinct resolved owners, purge tower on, two used slots,
  enforced support layers on a tilted belt) keeps refusing.
- Painted support facets on the z axis.
- Enforced support layers with support off: Native slices the shape
  the in-tree refusal test covers while Ares generation differs; a
  separate enforced-generation premise owns that mechanism and the
  refusal-to-witness conversion.
- Two-slot z-axis support+brim admission beyond the measured
  shapes; the slice-time probes bound this.

## Existing scaffolding

The `support_brim` shape predicate and `brim::enabled` are already
upstream-shaped; this slice only scopes where their results refuse.
The `slots == 1` arm's enforced-layers term is untouched.
