# Belt Z contouring with one placement

## Decision

Admit the Native-supported topology of one printable belt object with one
model volume, one model part, one active printing region, and one model
placement when `zaa_enabled` is true. Remove only the `placements == 2`
requirement from `belt/contour_admission.rs`.

Keep the one-object, one-volume, one-model-part, and one-active-region checks
in this slice. Multipart objects with several volumes or regions are a
separate follow-up because their contour generator behavior requires its own
failing-first measurement.

## Native behavior

Pinned Native OrcaSlicer is
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

`src/libslic3r/Print.cpp:3498–3508` schedules Z contouring for every
`PrintObject` whose `need_z_contouring()` returns true. The method at
`src/libslic3r/PrintObject.cpp:860–868` checks whether any printing region has
`zaa_enabled`. Native does not require two placements before scheduling this
step.

`PrintObject.cpp:870–905` transforms the raw model mesh using the first model
instance and contours each layer. A one-placement object provides the same
first-instance transform and reaches this generator normally.

The option is GUI-reachable in `src/slic3r/GUI/Tab.cpp:3083–3089` under the
Quality page's Z contouring group.

## Ares boundary

The current Ares admission in
`crates/ares-core/src/project_slice/belt/contour_admission.rs:8–27` requires
one resolved object, exactly two placements, one source volume, one model part,
and one active region. The Native-first premise showed that Native accepts the
same one-placement topology. The one-placement requirement is the only
predicate removed here.

No contour generator change is included because Native's one-placement
`contour_z` path uses the first and only model instance. Multipart volumes and
multiple regions remain for Slice 2.

## Parity contract

Add a public Rust API and CLI witness for a one-placement contoured project,
plus a one-placement contour-disabled control. Compare complete ordered Native,
CLI, and public API G-code after removing only the generator banner. Run
Native before Ares in Official and Seeded lanes.

## Sources

- `OrcaSlicer/src/libslic3r/Print.cpp:3498–3508`
- `OrcaSlicer/src/libslic3r/PrintObject.cpp:860–905`
- `OrcaSlicer/src/slic3r/GUI/Tab.cpp:3083–3089`
- `crates/ares-core/src/project_slice/belt/contour_admission.rs:8–27`
