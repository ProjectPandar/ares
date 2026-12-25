# `--export-3mf` route refusal ports (X8–X14)

Upstream: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/OrcaSlicer.cpp` load/merge/preset/option loop (`:1545-1975`, `:2009-3206`,
`:3850-4403`, `:5051-5066`, `:5268-5288`, `:5619-6274`, `:6423-6425`,
`:8050-8090`, `:8377-8405`) and `src/libslic3r/Format/bbs_3mf.cpp`
(`_BBS_3MF_Exporter`, `:6418-6910`, `:8296-8715`).

## Included

- **X11/X12 settings admission**: plain unsliced 3MF export accepts the
  machine-only, machine+process, three-entry and filament-typed
  `--load-settings` combinations Native admits (`OrcaSlicer.cpp:2009-2106`
  has no completeness or ordering requirement); duplicate machine preset files
  return Native's `InvalidPresetFile` diagnostic; saved projects with an
  embedded machine switch write `Metadata/process_settings_1.config` from the
  composed config (`:3009-3054`). Embedded dual-nozzle machines and SLA
  technology follow Native (`printer_technology` is written from the resolved
  run config, `:4241`; SLA is rejected by the late printer-technology check).
- **X13/X14 CLI routing**: `--slice 2` with presets on plain inputs, plain
  3MF `--convert-unit`, `--min-save` on unsliced plain/saved 3MF (writer
  `skip_model`, `bbs_3mf.cpp:7404,7437,7465`), `--load-defaultfila` (fills
  `--load-filaments`, `OrcaSlicer.cpp:1671-1702`), `--enable-timelapse`,
  `--export-statistics` on plain export, `--orient 2` and `--arrange 1`/`2`
  on plain 3MF, `--outputdir` with sliced single-plate saved STL routes.
- **Multi-input**: several STL inputs unsliced (`OrcaSlicer.cpp:4039-4056`
  merge then arrange each input) and several plain 3MF inputs unsliced with
  `--arrange`/`--orient`; source file/object provenance per input.
- **X10 saved no-volume arrange**: saved project whose split object has no
  model-part volume arranges using the default zero bounding box
  (`Model.cpp:1803-1813`, `BoundingBox.hpp:24`), matching Native success.
- **X8 plain admission**: plain 3MF submodel/duplicate-member, no-mesh,
  unknown member, OBJ, dual-nozzle and SLA preset routes; native parse
  failures (`zero build`, missing object, item path, root relationship, SLA)
  keep Native error class and message. Saved object provenance and
  component-only split members stay writer-produced.
- **Project-embedded presets** (`bbs_3mf.cpp:2060-2082,2824-2918,8208-8245`):
  `Metadata/{process,filament,machine}_settings_N.config` members are read
  in archive order, parsed through the shared config reader, and written
  through `save_to_json` (sorted keys, tab indent, `from:"project"`, parsed
  preset name and version, legacy substitutions, unknown keys dropped).
  Sliced and unsliced saved exports admit all embedded preset members,
  including empty, invalid, nameless and skipped ones. An empty
  `filament_settings_id` array is a typed refusal (`EmbeddedFilamentPresetEmptyId`,
  ARD-0124) because Native indexes `values[0]` on the empty list.
- **Object options**: `--clone-objects` (`OrcaSlicer.cpp:1677-1690`,
  `:1743-1749`, `:1940-1967`), `--repetitions` (`:4938-4958`,
  `PartPlate.cpp:4785-4849`), `--skip-objects` (`:6584-6680`) and
  `--ensure-on-bed` (`:6275-6281`). Clones share the mesh member of the first
  object. Copied instances carry the `ObjectBase` ids Native assigns
  (`Model.cpp:1267-1354`), counted by `ObjectIdCounter`.
- **Volume transforms**: `--scale`, `--rotate`, `--rotate-x`, `--rotate-y`
  (`:5069-5160`) and `--convert-unit`, in command-line order, on every input
  route. Plain inputs are grounded at load (`:1969-1978`), so a transform
  leaves their height unless `--ensure-on-bed` is given. A converted volume
  keeps the source offset of its unconverted mesh and is marked with
  `source_in_meters` or `source_in_inches` (`Model.cpp:1003-1043`). A scale
  factor that is not positive is `CLI_INVALID_PARAMS` (`:5143-5149`).
- **Object order**: an arrangement sorts the model's objects by packing order
  (`PartPlate.cpp:8381`). A sliced saved export writes its objects, plate
  members and stored members in that order.

## Deferred and handed over

- Saved-route admission gates (saved previews/auxiliary members/painted
  meshes/missing object settings/no volumes in `export/saved*.rs`), sliced
  export plate/load-filament/export-statistics members
  (`export/sliced.rs`, `sliced/member.rs`, `selection.rs`, CLI `saved.rs`
  load-filaments gate) stay with their owning chain.
- Saved volume-less `--orient 1` is a typed refusal instead of Native's
  SIGSEGV; see `docs/architecture/ard-0124-export-3mf-saved-no-volumes-orient-ub.md`.
- Several plain 3MF inputs with `--slice`, and a saved project followed by
  other models: Ares refuses the export, Native writes it.
- A plain 3MF with a Bambu `Application` entry and `--slice` 0 or 1.
- `--load-filament-ids` together with `--export-3mf`.
- `--repetitions` with `--skip-objects` and replacement presets on a saved
  project.
- Replacement presets with `--slice` 0 or above 1 on a project of several
  plates: `export_selection` does not receive them, so the archive holds
  G-code of the saved settings.
