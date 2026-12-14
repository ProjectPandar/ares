# Unsliced `--export-3mf` for a plain 3MF with several mesh objects

## Boundary and upstream behavior

This change ports one input shape of the unsliced `--export-3mf` route from
OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`): a plain 3MF
archive (root relationships, one model part, content types) whose model
carries several mesh objects with one identity build item each, no root
metadata, and no settings members.

Upstream, `_create_object_instance` (`src/libslic3r/Format/bbs_3mf.cpp:4361`)
creates one instance per build item; the CLI then arranges the first file's
objects because `need_arrange` starts true (`src/OrcaSlicer.cpp:1545`) and
only a bbl-family first file clears it (`:1768`); the arrange block at
`:5619` places every instance of the first model with the arrangement
kernel, and `rebuild_plates_after_arrangement` then sorts the model objects
by their instance's arrange order (`src/slic3r/GUI/PartPlate.cpp:8381`,
called at `OrcaSlicer.cpp:6093`), which fixes the exporter's resource and
backup-id numbering. The export action (`:8081`, `:8377`) stores the
arranged model with `Slic3r::store_bbs_3mf` (`bbs_3mf.cpp:9723`). Measured
on the pinned Native binary, the official and seeded lanes agree on every
member except the order of the `<object>` records in
`Metadata/model_settings.config`, which is pointer-keyed upstream
(`bbs_3mf.cpp:6218`, `:8306`) and therefore varies; the split-object member
block is written from a parallel loop (`bbs_3mf.cpp:7472`) and its order
likewise varies. Everything else — member list, build-item transforms,
settings (737 keys, no `upward_compatible_machine`), plate records — is
identical across lanes.

Rust destination: `crates/ares-core/src/project/export/geometry/load.rs`
(admission generalization on top of the project-loader geometry merge),
the plain branch of
`crates/ares-core/src/project/export/saved_presets.rs`, and the existing
CLI arrange for a plain project
(`crates/ares-core/src/plater/arrange_job/cli.rs`,
`arrange_cli_plain_project`), which exposes its recorded arrange order
for the export numbering.

## Current Ares gap

`geometry::plain` admits exactly one object and one build item: the
multi-object input refuses at the one-object guard before any geometry is
read. Settings sourcing and placement for several objects do not exist on
the plain route (the single-object arrange outcome in
`project_settings/embedded.rs` centers one footprint only).

## Contract

Extend only the plain route, only for this shape:

1. `geometry::plain` admits several mesh objects when there is exactly one
   build item per mesh object, every item is printable, and no object
   uses components. Geometry, name, source
   offset, and instance for each object come from the project loader as
   merged for the single-object case, taken in loaded object-id order;
   each part's `source_object` is its rank in that order. Root metadata
   admission, facet guards, member admission, and settings members are
   unchanged; components, repeated items per object, and unmatched
   objects keep refusing (the components shape is a separate slice).
   Build-item transforms, including rotations, are carried by the loaded
   instances into the arrange job below; a synthetic rotated two-object
   input exports member-equal to Native in both lanes.
2. Settings for a metadata-less, settings-less multi-object input come
   from the same defaults completion as the single-object case (empty raw
   through the embedded path; `OrcaSlicer.cpp:4255-4256`).
3. Placement: the loaded project is run through the existing CLI arrange
   for a plain project (`arrange_cli_plain_project`, the
   `OrcaSlicer.cpp:5619` block: plate initialization plus the ported
   arrange job) with the CLI argv rotation value and the default y-axis
   alignment. Instance transforms are then read from the arranged
   project, and the objects are sorted by the arrange order the job
   recorded (`PartPlate.cpp:8381`) before export numbering. The exported
   plate record lists every object instance in that arranged order, with
   identify ids allocated in build order. No second arrange setup is
   built on this route.
4. The single-object plain shapes keep their existing placement and
   settings behavior byte-for-byte.

## Included and deferred behavior

Included: several mesh objects, one item each, no metadata, no
settings members — the corpus input
`tests/parity/export-stl-plain-raw/multi.3mf` (identity items), with
transformed items carried through the same loaded-project path.

Deferred, each with its upstream reason:

- Components objects and repeated/transformed build items: upstream
  composes instance transforms through components
  (`bbs_3mf.cpp:4413`, `:4456`) and splits multi-instance objects of
  non-bbl files (`:2140-2185`). Separate slice.
- Root entries with other names: upstream stores every named entry in
  `metadata_items` (`bbs_3mf.cpp:4255-4258`); the plain route admits only
  `Application` and `OrcaSlicer`. Kept refused here.
- `model_settings.config` without `project_settings.config`: upstream
  parses model settings unconditionally (`bbs_3mf.cpp:2087-2095`). The
  Ares saved admission stops at the missing-settings upward check
  (`crates/ares-core/src/project/load.rs:205-211`). Separate slice.
- Empty `<build/>` and ill-formed model XML: Native refuses both
  (`src/libslic3r/Model.cpp:500-501`, `:495`); guards unchanged.

## Verification

Public-API parity case over the in-scope input: run both binaries with the
plain `--export-3mf` argv (no preset files, no transforms) in both lanes
(official and seeded) and compare the exported archives with
`compare_archive_members`, with exactly two accommodations: the
`<object>` records of `Metadata/model_settings.config` compared unordered
(the existing `object_record_permutation` rule) and the split-object
member block sorted by name (the parallel-loop order above). Every other
member, and the member list itself, stays strict.
