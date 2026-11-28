# BBL-family 3MF identity from the OrcaSlicer version tag

## Upstream contract

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
[`_BBS_3MF_Importer::_handle_end_metadata`](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Format/bbs_3mf.cpp#L4160-L4187),
sets the BBL-family bit for either of these model metadata entries:

- `Application` begins with the case-sensitive `BambuStudio-` or `OrcaSlicer-`
  prefix. The bit is set even if the suffix does not parse as a version.
- The exact `OrcaSlicer` tag holds a value accepted by `Semver::parse`
  (`libslic3r/Semver.hpp:63–72`). A missing or invalid version tag does not set
  the bit. An invalid tag also does not clear a bit already set by a valid tag
  or an Application prefix.

The `3mfVersion` metadata does not set the root bit. Classification is separate
from version selection. `bbs_3mf.cpp:1537–1551` returns the bit independently
of which parsed version is used for admission.

## Ares destination

In `crates/ares-core/src/project/load.rs:254–262`, extend
`ProjectDocuments::bbl_family_3mf` to recognize valid `OrcaSlicer` metadata in
the root model. Use the existing `project/preset_version.rs::parse` contract
rather than a tag-presence check or a new parser. Keep the existing graph-wide
Application prefix check without requiring a valid suffix. An external
component's `OrcaSlicer` tag alone does not classify the project. Do not
change version selection or admission.

**The valid root tag also enables upward-machine source capture** in
`load.rs:198–213`, under the existing CLI metadata and settings requirements.
`Model::read_from_file` passes the importer's classification to `CLI::run`
(`libslic3r/Model.cpp:466–472`, `OrcaSlicer.cpp:1758–1759`). Inside that same
BBL branch, `CLI::run` captures the original preset identities and reads
`upward_compatible_machine` (`OrcaSlicer.cpp:1818–1895`). The subsequent
upward discovery path uses that bit at `OrcaSlicer.cpp:2770–2774` and resolves
from the original printer at `:2821–2851`. Reuse the root predicate at both
load sites. Keep the source's existing settings validation and selection rules.

## Included and deferred consumers

- **Included:** the completed project classification and original-machine
  capture. Existing Ares consumers receive the corrected bit without changing
  their algorithms. In particular, `project/settings_export.rs:48–63` uses
  it to refresh retained filament presets for `--export-settings`. The
  corresponding Native lookup and insertion are in `OrcaSlicer.cpp:2793–2819`.
- **Deferred importer behavior:** new model-settings failure handling
  (`bbs_3mf.cpp:2087–2094`), third-party instance splitting, singleton renaming
  and transform baking (`:2140–2184`, `:3758–3762`, `:5556–5563`), and backup
  restoration remapping or save-time backup ID handling (`:3834–3871`,
  `:4401–4407`, `:7354–7362`). No changes to geometry, backup-ID rules, or the
  writer. Child `ObjectImporter` identity (`:5993–5998`) and backup restore
  (`:5751–5755`) use a separate bit and remain unchanged.
- **Deferred CLI behavior:** no new rules for file order, version admission,
  migration or default arrangement (`OrcaSlicer.cpp:1759–1818`), plate selection
  (`:2042–2046`), explicit process-difference bookkeeping (`:2348–2351`,
  `:3206–3208`), one-filament tower mapping and update/compatibility discovery
  (`:2531–2540`, `:2770–2774`), machine-switch process creation (`:3009–3027`),
  wrapping detection, bed-size comparison, older support and tower parameters,
  or sequential-print rearrangement (`:4288–4290`, `:4414–4428`,
  `:4461–4473`, `:5329–5342`). This slice does not change the separate
  metadata-only `UpwardMachineSource::from_project` reader.

## Observable contract

Generate a synthetic single-plate FFF project with a generic `Application`,
a valid root `OrcaSlicer` tag, and a retained filament preset with multiple
extruder variants. Run `--export-settings` on Ares and each pinned Native
lane using the same input and arguments. Compare the exported
`filament_extruder_variant` and `filament_max_volumetric_speed` vectors
exactly. The positive control changes only `Application` to an OrcaSlicer
prefix and produces the same retained-filament projection. Do not depend on
saved backup IDs, complete settings equality, or a Native process failure to
establish this contract.
