# Saved part metadata selection for plain 3MF export

## Native boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) creates each
loaded model volume through
`_BBS_3MF_Importer::_generate_volumes_new`
(`src/libslic3r/Format/bbs_3mf.cpp:5212`) and chooses at most one part's
`VolumeMetadata` for that volume before building it. In the subobject's
zero-based order it uses the entry at the same index when that entry's
`subobject_id` equals the loaded subobject id (`:5234-5237`); otherwise it
takes the first entry whose `subobject_id` equals the loaded id
(`:5238-5243`). When no entry matches, it keeps
`default_volume_data(sub_object->id)` (`:5235,5269-5272`), whose source fields
come from the empty `ModelVolume::Source` defaults
(`src/libslic3r/Model.hpp:836-846`): empty filename, both indices `-1`, zero
offsets, and false unit-conversion flags. The selected entry's metadata is
then applied in encounter order, including `source_file`, both `source_*_id`
values, the three `source_offset_*` axes, and both conversion flags
(`bbs_3mf.cpp:5440-5455`); a later duplicate key wins within that one entry.

The writer does not choose part metadata again. In
`_BBS_3MF_Exporter::_add_model_config_file_to_archive`
(`bbs_3mf.cpp:8328-8403`) it iterates the model's volumes in volume order and
emits each volume's own part id and subtype from the volume-to-object-id map
(`:8334-8344`), its name, matrix, and config, and its own source fields from
`volume->source` (`:8374-8393`), writing the source block only when
`volume->source.input_file` is nonempty (`:8380`). A later duplicate part `id`
in `Metadata/model_settings.config` cannot change an earlier volume's source.
The ordinary model-part load fallback fills an empty filename with the input
archive filename and fills only unset (`-1`) zero-based object and per-object
volume indices, without changing offsets, and only for `MODEL_PART` volumes
(`bbs_3mf.cpp:2360-2374`). Both sliced and unsliced CLI export pass the loaded
model to this writer (`src/OrcaSlicer.cpp:8081,8377-8405`).

## Ares destination and scope

`project/load/volume_metadata.rs::select` already implements the upstream
index-then-first-id choice for loaded volume metadata. Keep it as the only
selection point: include the selected `SourceProvenance` in
`SelectedVolumeMetadata` (cloned from `PartSettings::source_provenance` for a
selected part, or `SourceProvenance::default()` for the no-entry default), and
store it on the newly loaded `ProjectVolume` in
`project/load/assemble/volumes.rs::collect_volumes`. The default must have the
same empty filename, `-1` indices, absent offset overrides, and false
conversion flags as `ModelVolume::Source` (`Model.hpp:836-846`).

Remove the writer-side part lookup and occurrence count in
`project/export/saved.rs::from_saved_selection`. Its `saved_part` call takes
only the loaded volume and route flags;
`project/export/geometry/saved_part.rs::saved_part` reads the stored
`ProjectVolume` provenance instead of a searched `PartSettings` entry. An
absent or unmatched settings record therefore produces the default empty
source provenance instead of the deferred `expected saved part settings`
refusal. Keep `project/export/saved.rs::project_source_provenance` for the
bytes-only ordinary-model-part filename and zero-based index fallback, and
keep source-directory stripping; supplied offsets and indices remain
authoritative. `project/export/source_offsets.rs::seeds` remains an
independent offset-seeding rule and is not changed by this selection.

This covers plain unsliced saved 3MF export and any saved-model projection
using the same loader and writer boundary. It does not change geometry,
transforms, vertex or triangle order, mesh sharing, file/material/resource
handling, object/volume order, config serialization, source-offset seeding,
or the sliced scene projection in `project/export/scene.rs`. The orient and
arrange admission predicates (`saved_presets/orient.rs`, arrange admission)
are outside this slice. The full-path source mode remains deferred; the
writer keeps its existing basename behavior for a nonempty selected filename.

## Witnesses and controls

The six plain-route failing inputs are tracked Native-written archives exported
directly without a Native re-save, so their original part records are
preserved: `tests/parity/filament-override-range/base.3mf`,
`tests/parity/max-travel-detour/detour-3parts.3mf`,
`tests/parity/saved-fuzzy-painted/fuzzmultipart.3mf`,
`tests/parity/saved-painted/mshared.3mf`,
`tests/parity/saved-part-options/multipart.3mf`, and
`tests/parity/saved-seam-painted/seammultipart.3mf`. On the pre-fix base,
Native exits successfully in both the official and seeded lanes while Ares
refuses with the deferred `expected saved part settings` error. After the
change both exit successfully and ordered archive members match Native.

Five duplicate-part-id fixtures remain controls in both lanes:
`tests/parity/saved-sliced-painted/color-multipart.3mf`,
`tests/parity/saved-sliced-painted/seam-multipart.3mf`,
`tests/parity/shared-mesh-centering/local-id-bfs.3mf`,
`tests/parity/shared-mesh-centering/nested-bfs.3mf`, and
`tests/parity/shared-mesh-centering/same-path-repeat.3mf`. Each has two part
records with id `1` and two loaded volumes with id `1`, so the upstream
index-then-first-id rule chooses the first and second part records in order,
the same positional pairing the previous occurrence rule produced.
