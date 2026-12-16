# Positional saved 3MF inputs

A CLI slice may put a saved Bambu/Orca-family 3MF project and fresh models in the
same positional input list. The first input keeps the project state and the
remaining models are merged into it. `OrcaSlicer.cpp:1724-1768` also rejects a
saved-family 3MF that is not in the first position.

## Upstream behavior

- In the positional loop (`OrcaSlicer.cpp:1724-1768`), the first file is read
  with `LOAD_MODEL|ADD_DEFAULT_INSTANCES|LOAD_CONFIG|LOAD_AUXILIARY`. Later
  `.3mf` inputs are read as geometry; fresh STL/OBJ/plain inputs set
  `need_arrange` at `:1926-1928`.
- A later input whose model reports `is_bbl_3mf` is rejected at
  `OrcaSlicer.cpp:1759-1766` with `CLI_FILELIST_INVALID_ORDER`. The CLI prints
  `run found error, return -4, exit...` and writes the result error string
  `File list order to the slicer is invalid. Please make sure the 3mf in the
  first place.` with zeroed timing/height/density fields.
- `bbs_3mf.cpp:4155-4200` sets the BBL-family marker from the root
  `BambuStudio-`/`OrcaSlicer-` metadata or the OrcaSlicer tag. A missing input
  remains `-3`; a malformed archive or model remains `-6`; order rejection
  applies only after a later input is identified as saved-family 3MF.
- A first saved-family 3MF keeps its embedded printer/process/filament config,
  project documents, settings substitutions, objects and plate records. The
  CLI preset selection overlays that embedded config through the existing 3MF
  profile path (`OrcaSlicer.cpp:1624-1640,2750-2812,3301`), rather than starting
  from STL defaults.
- The merged model is ordered as the first project's objects followed by the
  fresh inputs in argument order. Existing fresh-input label accounting
  (`OrcaSlicer.cpp:1940-1967,4039-4056`) still applies, and the first saved
  archive participates in the same archive/merge object-id accounting as a
  first plain archive.

## Ares boundary

- `crates/ares-core/src/project/load/archive.rs`: `read_cli_geometry` detects
  saved-family metadata and exposes the order rejection. First-position saved
  loading uses the full project loader so embedded config/documents/plates are
  available instead of being reduced to `Vec<ProjectObject>`.
- `crates/ares-core/src/project/domain/multipart/cli_stl.rs`: the positional
  carrier gains a saved-first variant. Appending fresh models preserves the
  loaded project and input order, rebuilds labels with the existing
  `ObjectIdCounter`, and initializes the retained project's plate membership.
- `crates/ares-core/src/project/domain/profile_input/three_mf.rs`: first saved
  projects use `from_3mf_with_profiles` / `with_3mf_profiles`, so embedded
  settings and CLI preset overlays follow the same path as single saved 3MF
  slices.
- `crates/ares-core/src/project_slice/{cli_stl.rs,profile_entry.rs}`: the
  positional slice route constructs the retained saved project before applying
  placement, then slices its plates in selection order.
- `crates/ares-core/src/project/domain/plate_selection.rs`: retained plate
  records stay on the project; fresh instances are assigned to the first plate
  that intersects them as `PartPlate::reload_all_objects` does after a merge.
- `crates/ares-cli/src/direct_stl/inputs.rs` and `failure/*`: later saved-family
  archives map to the typed invalid-order failure (`252`/`-4`) with the exact
  stdout, empty stderr and result JSON above. Existing `-3` missing-file and
  `-6` malformed-model mappings remain unchanged.

## Included in this change

1. A saved-family 3MF in the first position is admitted and retains its
   embedded project config, documents and plate metadata through a positional
   merge with fresh STL/OBJ/plain inputs.
2. A saved-family 3MF in any later position is rejected with exit `252`,
   return code `-4`, exact stdout/stderr and result JSON.
3. Missing (`-3`) and malformed (`-6`) precedence is preserved for first and
   later inputs.
4. First-project retention and CLI preset overlays are compared against Native
   output for Ender-3, X1C and no-preset cases.

## Deferred to merged plate publication

- Rebuilding/recycling plates after arrangement across multi-plate saved
  projects (`T+S`, `X+S`, selector-specific plate filtering) and merged plate
  count/publication details are covered separately. This change keeps the
  retained plate records and assigns fresh instances to intersecting plates,
  which is sufficient for the single-plate retention and admission cases here.
