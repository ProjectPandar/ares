# Assemble-list 3MF export parity

## Upstream boundary

`--load-assemble-list --export-3mf` follows:

- `OrcaSlicer.cpp:823-1097` (`construct_assemble_list`): each manifest entry creates a
  temporary object; STL entries record `temp_model.objects.size() - 1` as
  `ModelVolume::source.object_idx`; OBJ entries create a temporary object in a fresh
  `Model` (`source.object_idx = 0`); clones (`copy_index > 0`) are `Model::add_object`
  copies that keep the source volume name (`<stem>_1`) and source object index while
  the object name is `<stem>_<copy_index + 1>`. `print_params` are deserialized into
  the object config and `height_ranges` into layer config ranges.
- `OrcaSlicer.cpp:5375-5606`: fixed plates translate instances by plate origin;
  arranged plates pack their selected items and set the fixed wipe-tower polygon
  `wipe_tower_ap.bed_idx = i` (`:5475-5489`). Finally `reload_all_objects(false, -1)`
  recomputes each plate's instance records from geometry (`PartPlate.cpp:7490-7545`).
- `bbs_3mf.cpp:6708-6711,7994-8048`: unsliced export writes stored layer-height
  profiles, layer config ranges (`Metadata/layer_config_ranges.xml`) and brim ears.
- `bbs_3mf.cpp:7365-7401,7532-7534,8306-8620`: `m_share_mesh` shares an equal mesh
  between the clone and its source: the clone's component references the source
  object file/id, its own split model file has no mesh resource, its UUID uses the
  shared suffix, its config part id matches the shared resource, and object config
  keys are emitted in sorted order.

## Ares changes

- `project/domain/assembly/list/append.rs`: track the temporary-model object index
  across all entries/clones (STL source index; OBJ keeps 0), keep clone volume name
  `<stem>_1` while naming clone objects `<stem>_<copy+1>`, store normalized
  `print_params` in `ProjectObject::config_edits`, and give all copies of one entry
  the same mesh-sharing key while each keeps its own volume id.
- `project/export/assemble.rs`: pass `layer_height_profiles::stored_members(objects)`
  on unsliced and sliced assemble exports; pass `MeshResources::for_selection(project)`
  so clone meshes use the existing shared-resource writer path.
- `project/export/assemble/package.rs`: merge extruder and saved/print metadata into
  sorted config-key order.
- `plater/arrange_job/cli/assembly_list.rs`: after packing, run
  `PlateList::reload_all_objects` and apply the resulting plate instance lists to the
  project; the fixed wipe tower keeps `bed_idx = plate` instead of being forced to
  bed 0, matching Native's fixed-item bin assignment for multi-plate lists.

## Included and deferred

Included: metadata (`print_params`, extruder ordering), layer config ranges and other
stored members on unsliced/sliced exports, clone names/source provenance/shared mesh
files and resource ids, plate instance reload, and arranged-plate transforms with the
wipe-tower fixed item.

Deferred/unchanged: slicing `height_ranges` (separate slice), assemble-list conflict
refusal (`get_conflict_string`), and Native's `height_ranges` slice crash.

## Verification

`crates/ares-cli/tests/orca_parity/cli_assemble/export_3mf_list.rs` adds archive
comparisons for clone/print-param/ranges metadata and a multi-plate arranged list
with a shared wipe tower; existing list export tests cover fixed and arranged plates.
