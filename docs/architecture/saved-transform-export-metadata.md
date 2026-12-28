# Saved 3MF export writes ordinary transforms and metadata

## Decision

The unsliced saved-project 3MF writer must not reject a loaded project because
an instance has a non-translation transform, the object has a module name or
metadata, the object has auto-drop disabled, or a part carries volume metadata.
The Native writer has no such shape predicate: it writes every loaded instance
matrix (`bbs_3mf.cpp:7425-7450`, serialized by `_add_build_to_model_stream`
at `:7869-7874`), the object's `auto_drop` flag (`:8313`), a nonempty
`module` metadata entry (`:8319-8321`), each part's `precise_seam_type`
(`:8345-8347`), name (`:8350-8353`), matrix (`:8362-8372`), source provenance
(`:8374-8387`), and sorted volume config keys (`:8395-8402`). Only the
Native loader's own matrix admission rejects an input, at
`bbs_3mf.cpp:4464-4472`: a build transform must be finite and invertible.

Ares previously refused non-translation instances through
`project/export/saved/transform.rs::supports_build_transform` and
`supported_provenance`; the refusal also blocked module names, disabled
auto-drop, precise-seam part metadata, and malformed or repeated source
provenance entries that Native round-trips.

## Ares boundary

- Delete the saved-instance shape predicate (`supports_build_transform`,
  `supported_provenance`, `safe_name`, `native_invertible_affine`) and the
  `saved model metadata or transforms` refusal. Loaded projects have already
  passed the loader's Native-compatible affine admission.
- Always project the loaded instance transform. Translation-only instances
  keep the existing `Instance::at` record; all others retain their full
  transform matrix (`project/export/xml.rs:108-110`).
- Preserve a nonempty object module name as the `module` metadata entry,
  written after the object name and before object config keys
  (`bbs_3mf.cpp:8315-8326`).
- Continue emitting part metadata from live volume state through
  `saved_part`: precise-seam type/name/matrix/source provenance first, then
  unit metadata and sorted volume config keys (`extruder`, modifiers, dormant
  precise-seam keys), matching `bbs_3mf.cpp:8340-8402`.

## Verification

Tests generate Native-written saved inputs from tracked seeds and edit only
the build items or model settings. They cover a rotated, nonuniformly scaled
and reflected instance; a part carrying `extruder` plus a precise-seam
modifier; negative and modifier volumes under a non-translation instance;
disabled object `auto_drop`; a nonempty object `module`; and two transformed
instances. Each exported archive is compared member-by-member against Native,
including `3D/3dmodel.model`, `Metadata/model_settings.config`, and resource
members. The Ares archive is then re-imported by live Native to verify the
original accepts and round-trips the output.
