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

The following consumers are included. Except for the documented export
refusal, the tag-only project enters the existing Ares path because it enters
the same Native branch as an Application-marked project. The algorithms and
other entry conditions stay unchanged. Paths below are relative to
`crates/ares-core/src/` unless noted; CLI citations refer to `OrcaSlicer.cpp`.

| Ares consumer | Included behavior and Native counterpart |
| --- | --- |
| `ares-cli/src/settings_export.rs:53` | Select the existing explicit BBL settings composer for supported preset argument shapes. Native collects original identities inside the BBL branch (`:1759,1818–1895`), applies the BBL mapping rule (`:2531–2535,4316–4345`), and writes the composed config (`:6326–6334`). |
| `profiles/entry/cli_presets.rs:82–107` and `project/load/profile_project.rs:59–60` | Expose the imported identity and admit the supported explicit BBL settings export. The importer returns the bit at `bbs_3mf.cpp:1537–1538`. The resulting CLI composition operates on the BBL identities and mappings above. |
| `profiles/load_settings/project.rs:81–95` | Refuse a saved `--export-3mf` machine switch that would require persisting an embedded process, as for Application-marked inputs. Native accepts the switch and creates an `(auto)` preset (`:2971–3052,8081`; `bbs_3mf.cpp:6777–6786,8208–8242`). Ares currently refuses the tag-only case as incompatible (`-17`) while already refusing the Application case as unsupported (`-13`). The tag-only case will use `-13` and still write no archive. The [embedded-preset export deferral](cli-export-3mf-independent-presets.md#included-and-deferred) remains in force. |
| `project/domain/profile_input/overlay.rs:57–92` | Use the embedded printer to evaluate the machine switch (`:1820,2971–2976`) and rename the retained process when the BBL switch calls for `(auto)` (`:3009–3052`). This includes the composed name, not archive serialization of that preset. |
| `project/domain/profile_input/three_mf.rs:52–113` | Pass the bit to compatibility adjudication and use the embedded logical filament count for CLI composition instead of starting from the explicit load count (`:1759,1893,2528–2535`). The non-BBL exception for retaining filaments with no selected slots does not apply. |
| `project/domain/profile_input/three_mf.rs:118–168` | Evaluate the switch as above. Fill defaults for retained preset identities (`:1818–1895,3167–3200`), use the original printer name when deciding if replacement limits apply (`:1820,3254–3331`), and apply the existing mapped prime-tower rule (`:2531–2535,4316–4345`). |
| `project/domain/profile_input/three_mf.rs:192–215` | Evaluate BBL bed changes and translate instances and wipe tower when required (`:1897–1912,4414–4443,4602–4690`); create the upward-machine key and size preset groups (`:1894,3202–3205`). The plater's full-configuration branch is unchanged. |
| `project/settings_export.rs:48–63` | Initialize the upward-machine key and refresh retained filament presets with the catalog (`:1894,2793–2819`). |
| `project_slice/compatibility.rs:77–158` | Use embedded identity for process-only and retained compatibility, and for a machine-only switch (`:1818–1895,2922–3004`). With both replacement presets supplied, compatibility still compares the supplied pair. |
| `project_slice/source.rs:149–165` | Use the saved CLI catalog route instead of the embedded-only route. Native fills the retained names in the BBL import branch and uses them for retained filament, machine and process lookup (`:1818–1895,2793–2819,3167–3200`). |
| `project_slice/state.rs:107–117` | Initialize using the saved BBL filament count and upward key instead of zero-filament bookkeeping (`:1893–1894,2528–2529,3202–3205,4243–4244`). |
| `project_slice/validated.rs:284–291` | Keep a supplied catalog for saved sliced 3MF export, allowing the same retained preset path as normal BBL slicing (`:1818–1895,2793–2819,3167–3200`). |
| `project/export/saved.rs:123` when saved backup IDs are available | Retain the root object's eligible backup ID (`bbs_3mf.cpp:4401–4407,7354–7362,7533–7534`). No change to UUID parsing, ID allocation, or filename generation. |

**Deferred importer behavior:** malformed model settings handling
(`bbs_3mf.cpp:2087–2094`), third-party splitting, renaming and transform baking
(`:2140–2184,3758–3762,5556–5563`), and recovery-mode ID remapping
(`:3834–3871`). The child `ObjectImporter` has its own identity and restore paths
(`:5751–5755,5993–5998`). No new parser or writer behavior is included.

**Deferred CLI behavior:** new rules for input ordering, version admission,
migration or default arrangement (`:1759–1818`), plate selector reset
(`:2042–2046`), non-BBL explicit process-difference bookkeeping
(`:2348–2351,3206–3208`), and wrapping, legacy support or tower parameters,
and sequential-print rearrangement (`:4288–4290,4461–4473,5329–5342`).
Writing the new embedded process preset is deferred, but using the existing
refusal is included. The separate metadata-only
`UpwardMachineSource::from_project` reader is unchanged.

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

Compare the base and final change in broad Official and Seeded parity scopes,
including the existing saved/direct slice, selected-profile, and
`--load-settings` cases for preset composition, filament slots and tower
mapping, machine/process compatibility, upward compatibility, layout, settings
export, and sliced and unsliced 3MF export. Run the workspace nonparity suite
as well. Keep the machine-switch refusal witness separate from Native parity:
its archive is not supported by Ares, but the refusal must identify that
limitation rather than report incompatible presets.
