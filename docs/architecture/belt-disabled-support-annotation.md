# Disabled belt support annotations with an unused filament

## Upstream behavior

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) uses the
following paths under `src/libslic3r`.

- `Model.cpp:2713–2720` excludes support blockers and enforcers when
  collecting volume extruders. `Print.cpp:689–714` combines model and
  region demand. An unused configured filament adds no tool change.
- `Print.hpp:506–508` and `PrintObject.cpp:962–1001` leave the support
  necessity check active when support is disabled. With no enforced layers
  and no raft, the object skips support generation.
- For enabled normal support, `PrintObject.cpp:5116–5117` invokes the
  support generator. `PrintObjectSlice.cpp:1738–1762` slices annotation
  meshes in the transformed belt frame. `Support/SupportMaterial.cpp:1404–1422,
  1592–1596,1741–1760` builds the masks, subtracts blockers and adds contacts
  under enforced regions. Those operations can change the toolpath.

## Admission boundary

Extend the unused-filament case in
`crates/ares-core/src/project_slice/belt/volume_admission.rs` for a single
printable placement with one model part and one support blocker or enforcer.
Both meshes must be nonempty. Require disabled support, one physical nozzle,
two configured filament slots and exactly one used slot in range.

Keep the existing annotation validation in `support_admission.rs`, including
checks for enforced support layers, raft layers, painted support facets and
an active brim. Keep the placement rules for distinct objects and copies.
Enabled support and repeated annotated placements with spare slots remain
deferred. The project retains its annotation through import and slicing.

## Verification

Compare the saved blocker and enforcer with the shared plain project obtained
by removing the second part, its component and its mesh. Slice plate 1 through
live OrcaSlicer, the public API and the CLI in both reference configurations.
Compare complete ordered G-code with only the generator line normalized.
Check that only the first tool prints, the second slot consumes no filament
and there are no support or support-interface sections. Compare complete CLI
reports with only elapsed times normalized, preserving warnings.
