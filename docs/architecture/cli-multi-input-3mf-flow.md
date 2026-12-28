# CLI multi-input 3MF export flow

## Upstream boundary

Native `--export-3mf` reads every positional input into its own `Model` and
merges them into one `Model` before the single placement/arrange/slice/export
flow (`OrcaSlicer.cpp:1728-1990,4039-4056,5619-6094,6423,8070-8110`). The
per-format loaders are `Model::read_from_file` (`Model.cpp:318-522`) for STL,
OBJ, AMF, DRC and 3MF; unknown extensions such as STEP throw inside that loader
and are reported as `CLI_DATA_FILE_ERROR` (`OrcaSlicer.cpp:1999-2002`).
Every positional 3MF replaces `plate_data_src` (`Format/bbs_3mf.cpp:2415-2423`);
the saved-plate filter uses the same `plate_id` passed to `Model::read_from_file`
(`bbs_3mf.cpp:2202-2222,2503-2519`).

## Ares destination

- `crates/ares-core/src/project/domain/multipart/cli_stl.rs` owns one
  per-format CLI loader returning `CliModel`; the CLI mixed/AMF/STL sliced
  paths and the core unsliced mixed loader call it instead of maintaining
  separate format branches.
- `crates/ares-core/src/project_slice/cli_stl.rs` captures
  `ArrangedExportLayout` from the arranged project for every sliced format
  when more than one plate exists, before plate views are applied.
- `crates/ares-core/src/project/export/arranged.rs` uses one print-object ID
  formula from the constructor count: `cli_loaded_object_id` plus the final
  `PartPlate`/`Print` and `Model original_model` constructors, plus the
  effective saved `plate_data_src` count and every final plate. The saved
  count is the last positional 3MF's plate records, not the current document
  plate list (`OrcaSlicer.cpp:4348,4701`; `PartPlate.cpp:5958-6010,6577-6615,
  8537-8560`; `Model.cpp:649-656`; `PrintBase.hpp:561`).
- Plain 3MF volumes not in position zero seed their source filename and
  provenance like position zero (`Model.cpp:515-516`, `bbs_3mf.cpp:2362-2374`).
  Multi-object AMF volumes keep distinct mesh sharing keys and their recorded
  mesh center offsets (`Model.cpp:2793-2809`, `STEP`/`AMF` loader boundary).
- Unsliced mixed export preserves the last 3MF plate records and, when arrange
  is disabled, the initial empty plate membership instead of assigning every
  merged instance geometrically (`OrcaSlicer.cpp:4699-4703`).
- CLI export failures retain `upward_compatible_machine`/`downward` reports
  and map mixed sliced empty-plate/validation failures through the same slice
  failure path as single-model exports (`OrcaSlicer.cpp:6560-6573,6924-6932`).

## Included and deferred

Included: mixed STL/OBJ/AMF/DRC/plain-3MF/saved-3MF lists, overflow plates,
slice selection `0/1/2/3` and `none`, arrange `none/0/1`, unsliced mixed
export, source metadata/offsets, result metadata on failures, and unknown
STEP-format model-read failure. Deferred: new format parsers beyond
`Model::read_from_file`'s existing Ares loaders and plugin/assemble-list
behavior.
