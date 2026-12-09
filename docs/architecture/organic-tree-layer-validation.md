# Variable layer validation for Organic tree supports

## Source boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) validates
Organic tree support compatibility in `src/libslic3r/Print.cpp:2429–2439`,
after the print-height check and before the tower checks. The decision is per
applied printable object, not per plate or printer preset:

- The resolved object has support material: support enabled, enforced support
  layers greater than zero, or raft layers greater than zero
  (`src/libslic3r/Print.hpp:506–511`).
- Its support type is a tree type (`src/libslic3r/PrintConfig.hpp:382–385`)
  and its style is explicitly Organic or Default. The latter uses the same
  condition as Organic; Hybrid, Strong and Slim do not enter this check.
- The source model has a stored layer-height profile or layer configuration
  ranges (`src/libslic3r/Model.hpp:461–464`). Custom layering alone does not
  imply variable heights.
- The object's effective profile is nonempty and fails
  `check_object_layers_fixed`. `Print.cpp:2355–2362` resolves this profile
  with the object's slicing parameters and `PrintObject::update_layer_height_profile`
  (`src/libslic3r/PrintObject.cpp:4604–4632`), using the normal stored-profile
  validation and range fallback.

When all conditions hold, return the generic print validation error
`Variable layer height is not supported with Organic supports.` The CLI maps
this validation error through its existing mapping
(`src/OrcaSlicer.cpp:7015–7040`); do not introduce a new exit code or a
support-generation admission error.

## Fixed-profile predicate

Port `check_object_layers_fixed` from `src/libslic3r/Slicing.cpp:882–914`.
It accepts only the four- or eight-scalar fixed profile shapes. The first
pair of heights must be approximately equal. For an eight-scalar profile,
the two middle Z values must be equal and the last two heights approximately
equal. The first interval must extend at least to half the first object layer
height plus epsilon, and its height must match the first object layer height.
If the nominal second-layer midpoint is above the profile top, the first
interval is sufficient. Otherwise, the midpoint must be at least epsilon
above the beginning of the final interval, whose height must match the
nominal layer height. Approximate scalar equality uses the upstream strict
absolute epsilon comparison (`src/libslic3r/libslic3r.h:319–323`).

This is a check on the resolved vector and its slicing parameters, not a
check on unique knot values, emitted layer heights, or the presence of a
profile member in the archive. Retain the existing validation of imported
profile and range data; do not define new behavior for malformed vectors
outside the upstream predicate's preconditions.

## Ares destination and scope

The guard belongs to applied-print validation
(`crates/ares-core/src/print/validate.rs:93–154`), at the seam after print-height
validation, with `PrintValidationKind::Generic` and the current plate index.
Use the same resolved printable objects, `SlicingParameters`, and
`update_layer_height_profile` as layer planning
(`crates/ares-core/src/project_slice/planning.rs:25–63` and
`crates/ares-core/src/project_slice/profile.rs:65–92`). Share their preparation
rather than resolving presets or sampling layer geometry again. The existing
applied-print validator remains the entry point for CLI and public validated
slicing; it does not become part of project loading, Plater editing, or
support-path generation.

This slice adds only the Organic/Default validation and the corresponding
fixed-profile predicate. Adaptive generation, smoothing, 3MF persistence,
normal and non-Organic tree generation, tower rules, and unrelated support
validations are unchanged.

## Public behavior checks

Use synthetic saved projects with the same source mesh and stock profiles.
Use a generated and saved nonuniform profile for the rejection witness.
Native and Ares must report the same validation message and exit behavior for
Organic and Default tree supports; no G-code may be emitted. Retain controls
for an ordinary uniform job and a valid stored profile that resolves to fixed
heights. With the same nonuniform vector, Hybrid tree support must still
slice with real support/interface paths and complete Native/Ares G-code
parity apart from the generator banner. Run both Native reference modes.
