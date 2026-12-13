# Unsliced 3MF export drops split members no build item reaches

## Native boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), the
headless CLI export of a saved project without slicing
(`--export-3mf OUT INPUT`) loads the first 3MF with
`LoadModel|LoadConfig|AddDefaultInstances|LoadAuxiliary`
(`src/OrcaSlicer.cpp:1749`, `Model::read_from_file` at `:1758`) and
re-exports it through `CLI::export_project` (`src/OrcaSlicer.cpp:8081`,
`:8377-8405`) into `Slic3r::store_bbs_3mf`
(`src/libslic3r/Format/bbs_3mf.cpp:9723`).

Split (`.model`) members are not enumerated from the archive. Only
targets of `3D/_rels/3dmodel.model.rels` relationships whose type ends
in `3dmodel` become sub-model paths (`bbs_3mf.cpp:5157-5159`); each
listed file is parsed (`:1881-1925`, objects merged at `:1927-1935`),
and model objects are then instantiated from the root model's build
items and components (`:1943-1953`). A listed split that no build item
reaches through components is parsed but never becomes a model object;
an unlisted split is never parsed at all.

The exporter writes split members only for live model objects
(`_add_model_file_to_archive` at `bbs_3mf.cpp:7159`, called at
`:6685`; component `p:path` values come from live volumes at
`:7532-7553`). An unreachable split therefore never reappears in the
exported archive, and nothing about its presence fails the load or
the export. There is no archive-member admission step anywhere on
this route; members the importer dispatch does not know are logged
and skipped (`bbs_3mf.cpp:2133`).

## Rust destination

On the Ares unsliced saved route, `from_saved_selection`
(`project/export/saved.rs`) computes the additional archive members
(paths that are neither core members nor volume source paths) and
`drop_explained_empty_splits` (`project/export/saved_assets/unsliced.rs`)
already drops the one case upstream also omits: a split member with
no mesh elements that an imported mesh-sharing reuse explains
(`bbs_3mf.cpp:7360-7362,7657-7659`, the empty split written for a
fully shared object). Every other additional member still fails in
`unsliced_admitted` with "additional saved archive members".

This slice generalises that drop step to the upstream rule: an
additional `.model` member is dropped when it is not a component
target of any object reachable from the root model's build items
(transitively through components, following `p:path` references).
Files the build reaches keep their current treatment — reached splits
whose meshes the loader assigned to volumes are not additional
members at all, and a reached split excluded from volumes by the
loader's mesh-sharing dedupe stays refused here. The previous empty-split rule is kept alongside reachability: an
empty split that an imported mesh-sharing reuse explains is dropped
even when a component references it, because the exporter writes
the sharing owner's split for that volume
(`bbs_3mf.cpp:7360-7362,7657-7659`).

## Included and deferred behaviour

Included: unsliced saved `--export-3mf` (plain and `--repair`, which
is unread on this route) for saved projects whose only additional
members are unreachable `.model` splits, in all three observed
flavours — splits listed in the model relationships but referenced
by no component, splits listed nowhere, and splits referenced only
by objects no build item reaches. The exported archive is otherwise
byte-for-byte the current unsliced output for the same project.

Deferred, keeping their current refusals on this route: additional
`Metadata/custom_gcode_per_layer.xml`, `Metadata/layer_config_ranges.xml`,
`Metadata/_rels/model_settings.config.rels` and sliced `plate_*.gcode`
members, unknown members (`00000.log` and similar), case-variant
member names, auxiliary directory members, the multi-nozzle machine
check in `project_settings::require_single_nozzle`, and reached split
members the loader's mesh-sharing dedupe leaves without a volume.
On the sliced route the unreachable-split drop already applied only
to the empty shared case; this slice does not change sliced-route
handling beyond the same reachability rule in the shared helper.

## Verification

End-to-end export cases over tracked saved projects carrying
unreachable splits, run in both parity lanes against live Native
with the identical census argv (`--export-3mf export.3mf INPUT`):
ordered member-name list equality and per-member byte equality under
the existing export harness normalization (`compare_archive_members`,
with only `object_record_permutation` for object records). Native
whole-file bytes are not used as the oracle because the archive
writer stamps wall-clock member times; member order and contents are
deterministic (verified by paired Native runs before this slice).
