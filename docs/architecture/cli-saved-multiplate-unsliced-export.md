# Multiple plates with cross-plate shared meshes in saved unsliced 3MF export

## Boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). The unsliced
`--export-3mf` path calls `CLI::export_project` with the whole loaded model
(`src/OrcaSlicer.cpp:8081`) after `store_to_3mf_structure` builds one plate
record per plate (`src/OrcaSlicer.cpp:7345`); it requests
`SplitModel|UseLoadedId|ShareMesh` (`src/OrcaSlicer.cpp:8400`). Several plates
with one object each is a normal GUI state; Save Project writes the same
strategy (`Plater.cpp:16323`), and `PartPlateList::store_to_3mf_structure`
(`src/slic3r/GUI/PartPlate.cpp:8422`) copies each plate's locked state, name,
config, and object/instance set into its plate record (`:8428-8441`).

In the exporter, resources are allocated per volume of each object with no
plate barrier (`bbs_3mf.cpp:7360-7400`): the shared-mesh map is keyed
project-wide by mesh pointer (`:7371-7392`), so a volume whose mesh was
already emitted by an object on an earlier plate reuses the owner's split
path and resource ID when the supported/seam/mmu/fuzzy/texture facet
annotations are equal (`:7379-7383`). Components follow the owner path and ID
(`:7528-7564`), every object keeps a split file (`:7360-7362`, empty resources
when fully shared because reused volumes define no mesh, `:7657-7659`), and
each part record carries the allocated or owner ID (`:8338-8340`).
`model_settings.config` then writes one plate block per loaded plate
(`:8438-8990`): plater_id/name/locked, the plate config keys that exist on
that plate (for example `bed_type`, `:8446-8449`), and that plate's model
instances with their loaded identify IDs (`:8575-8605`).

The prior slices admitted one loaded plate on this route
(`cli-saved-multi-object-export.md`, `cli-saved-cross-object-shared-mesh.md`,
`cli-saved-multipart-unsliced-export.md`; their Deferred lists name multiple
plates and cross-plate owners) and refused a Native-written two-plate archive
at the admission check. The sliced route is unchanged by this slice.

## Included

- One-or-more loaded plates on the saved unsliced route, under the existing
  admission (one printable instance per object, at least one ordinary part,
  translation-only transforms, unpainted meshes). The `plates().len() != 1`
  checks in `export_saved` (`project/export/saved_presets.rs`) and in the
  saved-route sharing plan (`project/export/mesh_resources.rs`) are lifted
  for this route only.
- Saved instance records are grouped by their loaded plate, in plate order,
  with the loaded identify ID (or the allocated label where none was saved,
  as today), mirroring the per-plate instance loop (`bbs_3mf.cpp:8575-8605`).
  An object no plate record lists is placed as the CLI load places it:
  `load_from_3mf_structure` rebuilds membership geometrically
  (`PartPlate.cpp:8537-8690`, `OrcaSlicer.cpp:4701`) — the first plate
  whose build volume intersects the instance hull box
  (`PartPlate.cpp:7490-7544`, `:4619-4638`); outside every plate it
  stays unassigned. A Native-written project can carry such objects
  (a plate block without instance records).
- One plate block per loaded plate in `model_settings.config`: plater_name
  and locked are carried from the loaded plate metadata, `bed_type` is
  written per plate only where that plate carried the key (Cool Plate when
  unparseable, as today), and `filament_map_mode` stays `Auto For Flush`.
  Single-plate output is byte-identical to before.
- `Metadata/filament_sequence.json` carries one entry per plate on the
  unsliced route; a single plate keeps today's bytes.
- Cross-plate ShareMesh reuse follows the existing project-wide plan: the
  reuse consumes no resource ID, its component and part record point at the
  owner's split path and ID, the fully shared object keeps an empty split
  file, and parent object IDs follow allocated meshes. Projects with no
  reuse keep fresh allocation, unchanged.

## Deferred

- Multiple instances per object on any plate, and per-plate thumbnails or
  previews beyond the existing first-plate handling.
- Non-ordinary volumes on the unsliced route, painted facets, parametric
  shapes, per-part options beyond the extruder override and source
  provenance, multipart objects with non-translation instance transforms,
  and custom-gcode-per-layer members.
- Any sliced-route admission or parity change, and the separate
  retained-settings `project_settings.config` refresh.

## Public verification

Generate the two-plate input at test time with live Native from the tracked
`shared-mesh-centering/plate-local.3mf` seed (two plates, one ordinary part
per object, the second object a shared-mesh reuse of the first; no committed
Native output). Run both executables with `--arrange 0 --export-3mf` (no
`--slice`) and compare whole archives via `compare_archive_members`:
`3D/Objects/*.model` block unordered, `model_settings.config` object records
unordered, every other member strict. Both lanes, failing-first on the final
tests; the saved unsliced cohort and the `export_3mf` cohort show no newly
failing case in either lane.
