# Belt By-object printing with generated support

Source: OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Source citations are relative to `src/libslic3r`; Rust paths are relative to
`crates/ares-core/src`.

## Decision

Admit a belt plate using By-object sequencing when its distinct model objects
have valid generated support. The measured witness has two separated belt
objects, `print_sequence = by object`, `enable_support = 1`,
`support_type = normal(auto)`, `support_style = grid`, and
`support_on_build_plate_only = 0`. The matching control changes only the
sequence to By layer. Both objects generate support material.

This slice removes only the support rejection from
`project_slice/belt/sequential_admission.rs`. It retains the used-material,
marked-purge, spiral-mode, custom layer G-code, brim, and all other belt and
sequential admission predicates. It does not alter support generation,
support clipping, support styles, floor transforms, or any belt
support internals.

## Upstream boundary

`Print.cpp:2238–2254` runs sequential clearance validation when By-object has
multiple model objects or instances. The witness retains separated placements
inside Native's clearance envelope.

`PrintObject.cpp:962–1017` clears support layers, checks support configuration,
generates support material when needed, and completes the support step.
`GCode.cpp:2317–2387` combines each object's model layers and support layers
into the records that are emitted.

`GCode.cpp:3506–3531` counts each object's model and support layer heights
separately in the By-object branch. `GCode.cpp:3614–3648` orders object
instances and prepares sequential tool state. These paths already emit
object-local support under By-object sequencing; the admission change only
allows the measured input to reach them.

## Rust destination

`project_slice/belt.rs:97–102` dispatches By-object belt admission to
`belt/sequential_admission.rs`. The current sequential predicate requires every
printable object to satisfy `!object.object.enable_support.0`. Remove only that
predicate. Do not change `belt/support/*`, `belt/brim/*`, or the separate
support admission and geometry paths.

## Public witnesses

The parity test starts from the existing two-object
`tests/parity/belt-placement/by-object.3mf` project and dynamically replaces
both referenced mesh resources with the existing cantilever mesh from
`tests/parity/belt-tree-support/hybrid-cantilever.3mf`. It scales the mesh Z
coordinates to keep both objects in the Native sequential-clearance envelope,
then enables ordinary GUI-reachable normal automatic Grid support. This keeps
two distinct model objects and produces actual support G-code for each.

Run Native official before seeded Native and compare complete ordered
Native/API/CLI output using the parity harness normalization. The positive
witness must fail first at `belt_printer: instances` on the unmodified Ares
tip, then slice and match Native after the admission change. The By-layer
active-support control must remain accepted and whole-G-code equal.

If whole-G-code comparison shows an emission-order mismatch requiring a change
under the belt support internals, stop and request review before coding.
Do not store Native output in the repository.
