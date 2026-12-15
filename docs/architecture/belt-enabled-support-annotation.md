# Enabled belt support annotations with an unused filament

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) separates
filament selection from support geometry. Paths below are in `src/libslic3r`.

- `ModelVolume::get_extruders` in `Model.cpp:2713–2720` returns no extruders
  for blockers and enforcers. `Print.cpp:689–727` collects object tools from
  regions, model volumes and height ranges. With both support selectors zero,
  `Print::support_material_extruders` and `append_support_extruders` in
  `Print.cpp:730–769` use the object tools. A spare slot adds no tool change.
- `PrintApply.cpp:1956–1959` creates a separate `PrintObject` for each belt
  instance. `PrintObject.cpp:5095–5127` runs normal support in that object's
  local frame and restores the global layer heights afterwards.
  `PrintObject::slice_support_volumes` in `PrintObjectSlice.cpp:1738–1762`
  slices the annotation at the owner's layer planes with the belt transform.
- `Support/SupportMaterial.cpp:2195–2202,1404–1422` builds the normal support
  masks. Lines 1592–1597 subtract expanded blockers from automatic overhangs
  and sharp tails. Lines 1741–1761 intersect enforcers with the current slice,
  remove the expanded lower slice and add contacts.

## Rust boundary

Extend the unused-slot branch of `admits_volumes` in
`crates/ares-core/src/project_slice/belt/volume_admission.rs` for enabled
support. Require two configured slots, one nozzle, one used slot in range,
zero support and interface selectors, and no belt purge or marked object.
The only printable source must have one model part and one support annotation,
both with nonempty meshes and default volume region settings.

For by-layer X-axis belt slicing, admit one placement with an automatic Grid
blocker or a manual Grid enforcer. Also admit a blocker on two copies of the
same source that differ only in lateral position. Reuse `lateral_placement_frame`
and the existing copy checks. Keep `support_admission.rs` responsible for the
annotation mode and exclusions for support paint, active brim, enforced layers
and rafts. Keep material checks for mixed filaments and painted assignments.

The existing `support_material/project.rs` and `project/annotations.rs` already
slice the masks for each placement. Leave generation, emission, single-slot
projects and [disabled annotations](belt-disabled-support-annotation.md)
unchanged. Defer other layouts, repeated enforcers, explicit support selectors
and additional used tools.

## Verification

Slice each of the three Native-saved projects and its plain counterpart with
the annotation removed. Also slice the original two-copy blocker project before
resaving. Check outer walls, support and interface extrusion on each annotated
placement. The automatic controls retain both support roles, while the manual
control prints neither. Check that only T0 prints and slot 2 consumes nothing.

Compare complete ordered plate 1 G-code from the public API and CLI with live
OrcaSlicer in both reference configurations. Normalize only the generator line.
Compare the CLI reports including warnings after normalizing only elapsed times.
