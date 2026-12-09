# Painted Tree Hybrid support on multiple lateral belt copies

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) creates a
separate `PrintObject` for each printable belt instance
(`src/libslic3r/PrintApply.cpp:1953–1979`). Each support pass projects the
shared model-volume paint through that instance's sliced transform
(`PrintObject.cpp:5494–5519`). The non-Organic tree path projects blockers
and enforcers together (`Support/TreeSupport.cpp:1174–1178`), subtracts
blockers (`:1254–1260`), appends enforced contacts (`:1275–1282`), and for
plate-only routing drops nodes that cannot reach the build plate
(`:2987–2995`).

The Ares admission seam is
`crates/ares-core/src/project_slice/belt/painted_support.rs`. Extend the
existing X/+30° automatic Tree Hybrid paint admission to the per-instance
layout already represented by the resolved print objects. Reuse shared facet
projection and non-Organic support generation for each resolved instance.

## Scope and invariants

Admit blocker, enforcer, and mixed paint on plate-only X/+30° Hybrid
lateral copies of one single-part owner. Require one resolved print object
per printable instance and reuse `lateral_copies_frame`, which checks for
matching linear transforms, Z and along-belt translations, and distinct
lateral offsets. The predicate applies to any copy count that meets these
conditions and the existing filament, volume, annotation, brim, raft, and
enforced-layer guards.

## Verification

Use the synthetic slim shelf with two lateral copies at the same rotation and
scale. Paint one shared facet as a blocker and another as an enforcer. Run
Native before Ares in official and seeded lanes. Keep an unpainted two-copy
control, a mixed-painted support-off control, and a single-copy mixed-painted
control. Compare complete ordered Native, CLI, and public API G-code after
removing only the generator banner. The painted two-copy witness must retain
support extrusion in both copy regions; the controls must remain Native
matches.
