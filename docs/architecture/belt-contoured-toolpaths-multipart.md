# Belt Z contouring with multipart volumes and regions

## Decision

Admit Native-supported belt objects whose Z contouring is enabled across
multiple model volumes and active regions. Remove only the remaining
single-volume, single-model-part, and single-active-region topology limits from
`belt/contour_admission.rs`. Do not add a new refusal.

This is Slice 2 after the accepted one-placement slice. The one-object bound
remains unchanged in this slice; multiple resolved print objects are outside
scope and require separate Native evidence.

## Native behavior

Pinned Native OrcaSlicer is
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

Native schedules Z contouring for each object needing it in
`src/libslic3r/Print.cpp:3498–3508`. `PrintObject::need_z_contouring()` at
`src/libslic3r/PrintObject.cpp:860–868` scans all printing regions and returns
true when any region has `zaa_enabled`; it does not require one region.
`PrintObject::contour_z()` at `:870–905` builds its indexed mesh from the
object's raw mesh and applies `make_contour_z` to each layer. The raw model
mesh includes the object's model volumes, so Native does not impose Ares's
one-volume or one-part admission limits.

The Z contouring setting is GUI-reachable under Quality → Z contouring in
`src/slic3r/GUI/Tab.cpp:3083–3089`. Multiple model volumes and material
regions are GUI-reachable through the object/part and filament assignment
controls; the measured premise uses the existing multipart belt fixture.

## Ares implementation boundary

Ares's current contour generator already constructs an indexed mesh from every
`ModelPart` volume in `project_slice/contour_z/mesh.rs` and iterates every
active region in `project_slice/contour_z/entities.rs`. It also uses the
region-specific options while applying contour paths. The current admission
restriction in `belt/contour_admission.rs` blocks the Native-admitted
multipart topology before this existing generator can run.

The Native-first multipart witness uses two model volumes and a
`wall_loops=2` override on the second volume, producing several active process
regions while `zaa_enabled=1` remains enabled for the object. Native accepts
this input in both lanes. The failing-first multipart parity witnesses measure
whether any additional generator correction is required. If output differs
after admission is opened, port only the behavior traced to the cited Native
`contour_z` path. Preserve all existing contour geometry, region ownership,
and path-role behavior.

## Parity contract

Add public Rust API and CLI witnesses for an object with several model volumes
and active regions, plus a multipart contour-disabled control. Compare complete
ordered Native, CLI, and public API G-code after removing only the generator
banner. Run Native before Ares in Official and Seeded lanes. Keep one-placement
coverage and controls intact.

## Sources

- `OrcaSlicer/src/libslic3r/Print.cpp:3498–3508`
- `OrcaSlicer/src/libslic3r/PrintObject.cpp:860–905`
- `OrcaSlicer/src/slic3r/GUI/Tab.cpp:3083–3089`
- `crates/ares-core/src/project_slice/belt/contour_admission.rs:8–27`
- `crates/ares-core/src/project_slice/contour_z.rs:20–63`
- `crates/ares-core/src/project_slice/contour_z/mesh.rs:25–75`
- `crates/ares-core/src/project_slice/contour_z/entities.rs:45–104`
