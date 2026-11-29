# 3MF model import strategy and origin

## Source boundary

This slice rewrites the model/config load distinction in OrcaSlicer pinned at
`345efec64c7b95a05ce5cf96df0dde66a158835c`; it does not introduce an Ares slicing
pipeline or a general parse-error fallback.

The owning library boundaries are `src/libslic3r/Format/ProjectStrategy.hpp`
(`LoadStrategy` bit values and all-bits membership), `Model.cpp:522–604`
(`Model::read_from_archive`), `Format/3mf.cpp:319–378` (`PrusaFileParser`), and
`Format/bbs_3mf.cpp:1483–1560,1979–2128,4160–4188` (load flags, config selection,
and generator/version metadata), plus `bbs_3mf.cpp:2790–2810` (nonfatal project
JSON config loading). Version parsing/rendering/comparison belongs to
`src/libslic3r/Semver.hpp` and `deps_src/semver/semver.c`
(`semver_parse_version`, `semver_compare`, `compare_prerelease`). The application
decision is a separately cited
rewrite of `src/slic3r/GUI/Plater.cpp:9063–9090,9240–9395`; its dialogs are not
library behavior and are not represented as Native CLI execution.

Rust destinations are a byte-oriented `project/import` boundary in `ares-core`,
model-only assembly alongside `project/load`, and import entry methods on
`PlaterSession`. `ares-wasm` and `web/packages/ares-wasm-js` expose this boundary;
`web/app/src/state/actions.ts` and the existing shell own choice/presentation only.
No filesystem, terminal, wxWidgets, OpenGL or GUI dependency enters core.

An imported plater session owns the returned `Project`, corresponding to the GUI's
held `Model`. Slicing passes that model into the incumbent project-state preparation
seam rather than reopening the archive with the project-only loader. This follows
`PrintApply.cpp::Print::apply(const Model &, DynamicPrintConfig, bool)`: the model
and current configuration enter the same existing slicing lifecycle. Slice-local
model/config copies retain shared mesh storage; session edits are already applied
and are not replayed onto the imported model. User overrides and later selected
preset changes reuse the existing configuration application. Legacy byte-input
session/project behavior remains unchanged. No temporary archive or second slicing
pipeline substitutes for this loaded-model seam.

The public adapter is a new 3MF archive-import entry corresponding to
`Model::read_from_archive`, reusing `ProfileSliceRequest` for filename, selected
profiles, placement and user overrides. It accepts the requested strategy and
returns the model plus origin, version, loaded-config information and the effective
import decision/message. Existing STL and project-load interfaces are unchanged.
WASM/web 3MF import switches exclusively to this entry; the old web 3MF path is not
retained as a parallel fallback. Existing project/model data can be reused as a
temporary compatibility shell, not as a separate Ares-owned model-loading pipeline.

## Strategies and results

The public entry accepts the upstream `LoadStrategy` mask, not a replacement
two-case strategy enum:

```rust
pub async fn import_three_mf(
    input: impl AsRef<[u8]>,
    strategy: LoadStrategy,
    request: ProfileSliceRequest<'_>,
) -> Result<ThreeMfImport, SliceError>;
```

`request.selection_json` supplies an explicit current machine/process/filament
selection when one exists. A blank session can use the existing
`{ "from_project": true }` selector: when model+config loading produces a usable
project, its embedded configuration establishes the current presets. A preexisting
selection is not a prerequisite for opening a normal project. This follows
`Plater.cpp:9240–9395` and
`PresetBundle.cpp::PresetBundle::load_project_embedded_presets` (1184–1205), not a
legacy project-loader retry. The config-to-current-preset ownership also follows
`Plater.cpp:9630` calling `PresetBundle.hpp::load_config_model` and
`PresetBundle.cpp::load_config_file_config` (6122–6320): a successful project
establishes the machine/process/per-filament presets, rather than requiring
preinstalled catalog records with those names.

A plater exposes that current preset state through the incumbent
`ParsedPresetBundle` envelope. Its option projection reuses the existing
`Preset.cpp` machine/process/filament keysets; values for each filament come from
that slot, and an edited current preset is read with the existing override
application. The read-only view does not mutate the held model or persist imports.
The WASM adapter can use these current presets for the next geometry import even
when they originated in a project outside the installed vendor catalog. This is a
compatibility representation of the cited `PresetBundle` split, not a second
configuration model. Filesystem preset persistence, collision dialogs, published
project overlays, and additional nozzle-volume variants remain deferred.

Selected-preset settings reads also use the held model. `PlaterSession::profile_settings`
returns the incumbent `ProfileSettings` envelope through `ProjectSource.loaded` and
the same selected-profile overlay used by slicing. It neither reopens imported
archive bytes through the legacy loader nor runs a slice to obtain settings. This
is the read-only `PresetBundle::full_config` / edited-Tab view already exposed by
the byte-oriented profile API, not a second configuration resolver.

Only the effective geometry path requires a complete explicit current selection:
when project configuration is unavailable or the strategy does not load it, a
blank session receives `3MF geometry import requires explicit current profile selection`.
This is request validation, not a Native model/archive rejection. The web prompts
the user to choose printer, process and filament in the sidebar before importing
again; it neither chooses defaults nor queues an automatic continuation. Successful
project import adopts its embedded presets as current; successful geometry import
keeps the existing selection. Existing profile/project APIs retain their
`from_project` behavior unchanged.

`LoadStrategy` preserves upstream values: Default0, AddDefaultInstances1,
CheckVersion2, LoadModel4, LoadConfig8, LoadAuxiliary16, Silence32, ImperialUnits64,
and Restore`0x10000 | 4 | 8 | 16 | 32`. Its raw-mask constructor and `bits` retain
the requested mask; `contains` uses upstream all-bits membership and `|` combines
flags. The two application choices pass project mask30 or geometry mask4.

This slice implements model/config loading, default-instance creation and version
checks at their cited library boundaries. Restore, auxiliary assets, Silence and
ImperialUnits behavior is deferred. Accepting these bits does not claim those
behaviors are implemented: `info.strategy_mask` preserves the complete request,
and `info.deferred_strategy_mask` explicitly reports bits outside the implemented
`0x0f` scope, including unknown bits. A project request therefore reports its
auxiliary bit as deferred. No filesystem restore, auxiliary copying, message
suppression or imperial conversion is silently simulated.

Flags follow the selected importer, not a uniform Ares filter. Prusa dispatch
always calls `load_3mf(..., true)` (`Model.cpp:537`), loading the model and checking
its format version even when LoadModel/CheckVersion are clear. Its ignored Bambu
JSON does not become loaded config merely because LoadConfig is set. Bambu/Other
can successfully return no objects when LoadModel is clear, independently load
recognized global config, and still report origin/version metadata. The library's
post-load AddDefaultInstances pass does not resurrect discarded resource objects.
An empty build is accepted by Bambu with zero objects but rejected by Prusa; the
byte API must not apply the old project's unconditional nonempty-model requirement
to both dispatches.

`ThreeMfImport` returns `model: Project` as the existing compatibility shell and
`info`: origin, Native-format file-version text, loaded global config key/value map,
requested/deferred masks, effective project-versus-geometry decision and optional
upstream geometry-message key. Origin and the effective decision are different:
a BambuStudio origin does not by itself mean its project config is unusable.
Existing object/volume override getters become public read-only APIs with their
necessary typed exports; the result does not duplicate per-model config snapshots.

Geometry import takes the current composed preset selection through the existing
profile/config API. It does not silently select a different printer or filament,
apply embedded project presets, or reset the receiver's current selection. Core
owns the import decision; the web displays the returned key using the exact
upstream string. No adapter reimplements origin/version branching.

Opening an existing supported project retains the existing project load/slice
contract. The present `load_project` path is a project-specific compatibility shell,
not a model-only importer: it requires model settings, slice info, filament sequence
and project JSON before constructing a project. Geometry import must not call it,
catch its error and retry. The existing model graph, transforms, mesh preparation,
profile composition and plater machinery are reused at their owning boundaries;
no temporary archive rewrite or second XML reader substitutes for missing metadata.

The exact import entry signatures and retained per-model config mapping are bound
to the Native library observations before production implementation. A geometry
strategy is not permission to erase all object/volume config: Prusa's model config
is explicitly retained by `Plater.cpp:9243–9246`, and the following reset branch
at9370–9395 preserves extruder assignments. That reset is a final `else if` after
the four known-origin branches, not a common post-load operation. Retention follows
the actual branch and load flags, not an independently designed blanket reset.

## Library origin and version

`Model::read_from_archive` runs `PrusaFileParser` before selecting its importer.
That detector inspects `3D/3dmodel.model` only when its specific model relationship
part is absent. Its actual metadata/character matching, including literal names,
is ported rather than replaced with a filename heuristic.

Otherwise the Bambu importer recognizes `Application` values beginning with
`BambuStudio-` or `OrcaSlicer-` and parses their suffix as a version. A successfully
parsed literal `OrcaSlicer` metadata tag takes precedence over the Application
version and classifies as Orca. Without that tag, the family flag determines Bambu
versus Other (`Model.cpp:550–554`, `bbs_3mf.cpp:1537–1554,4172–4187`).

The existing `bbl_family_3mf` flag is not a complete origin classification; keep its
current consumers working without treating it as the new origin result. Version
comparisons follow upstream Semver behavior, including prereleases, not lexical
string comparison or a locally invented numeric encoding. The cited parser accepts
two, three or four numeric components. A fourth component combines the third/fourth
as Native's `third * 100 + fourth` patch; three-component input keeps its patch
unchanged. `Semver::to_string` renders that patch as quotient/remainder around100,
so input2.3.2 reports2.3.0.2. Prerelease numeric identifiers compare numerically,
numeric identifiers precede nonnumeric ones, and remaining identifiers compare
lexically then by length/count. Literal `dev` ranks above other prereleases but
below a release. Build metadata is retained in version text but ignored in ordering.
These are source-owned compatibility rules, not a replacement generic SemVer API.

## Application decision and messages

For a project-opening strategy, Plater augments a model+config 3MF load with
`LoadAuxiliary`, and any config load with `CheckVersion` before calling the library
(`Plater.cpp:9063–9070`). Explicit geometry uses `LoadModel`, without `LoadConfig`.
These distinctions govern whether project/embedded settings are consumed; missing
project parts are not automatically malformed geometry.

After a successful library load, the application applies the ordered source chain:

- Prusa disables project config loading, retains model config, and shows
  `unsupported_geometry` unless the chosen action is already Import geometry only.
- Tagged Orca retains the source's preceding migration/newer-version branches.
  Only the subsequent `load_config && config_loaded.empty()` branch selects
  `old_orca_geometry`; an old tag alone does not select geometry.
- Untagged family files through2.3.2 are treated as older compatible projects.
  After the preceding migration branch, empty loaded config while loading config
  selects `older_geometry`.
- Untagged BambuStudio versions above2.3.2 select `bambu_geometry` only when loading
  config and the loaded config is empty. With nonempty config they remain projects.
- Other files with empty config while loading config become geometry silently.
- The remaining source cases are handled in their original order, including the
  final config-empty case and the reset branch. A fall-through is not generalized
  to an unconditional retry or new rejection.

Message keys map to the source strings:

| Key | Text |
| --- | --- |
| unsupported_geometry | The 3MF is not supported by OrcaSlicer, loading geometry data only. |
| old_orca_geometry | The 3MF file was generated by an old OrcaSlicer version, loading geometry data only. |
| older_geometry | The 3MF file was generated by an older version, loading geometry data only. |
| bambu_geometry | The 3MF file was generated by BambuStudio, loading geometry data only. |

The existing CLI's first3MF path always uses `Model::read_from_file` with config
(`OrcaSlicer.cpp:1741–1757`); it neither executes this GUI chain nor uses the same
Prusa-dispatch entry. CLI slice success does not show that a GUI notice occurred.

## Model errors remain errors

`Model.cpp:557–558` throws when the library importer reports failure. Plater catches
configuration/model exceptions at9886–9894, shows an error and continues to the next
file. It does not retry as geometry. Both requested strategies therefore preserve
hard geometry/XML failures, missing referenced meshes, invalid package relationships
and the existing untrusted-input resource boundaries. Do not broaden unrelated
package, element-namespace or required-extension policy under this slice.

A config part intentionally not consumed by a model-only strategy is different
from a failed model parse. In addition, `_extract_project_config_from_archive`
(`bbs_3mf.cpp:2790–2810`) records `load_from_json` failure and returns from a void
extractor without rejecting the model. The Native probe accepts a malformed `{`
project-config document with empty loaded config under both strategies. Rust must
port this specific nonfatal config-loader behavior; it must not invent a hard
rejection or implement it as catch-and-retry around `load_project`. Archive/resource
limits and model/XML failures are not softened. No upstream crash or undefined
behavior is copied into Rust or converted into a newly invented refusal.

## Web surface

Preserve the incumbent desktop slicer shell, tokens and dialog grammar; this is a
functional extension, not a redesign. The explicit File/Import geometry path selects
the model-only strategy. A 3MF drop offers the source's Open as project and Import
geometry only choices, with OK and Cancel (`ProjectDropDialog`,18645–18692).
`LoadType::LoadGeometry` maps to model-only load (`Plater.cpp:16197–16210`).
Cancel leaves the prior model/presets intact. A failed import also leaves the prior
session intact. A blank session opens a normal model+config project and adopts its
embedded presets; a geometry-only file without current presets instead prompts for
sidebar selection without staging/resuming the import. Successful geometry import preserves the selected presets and
supports the existing editable plater and slice/export flow. Messages are shown
from the core result, not inferred from a thrown project-load error.

## Included and deferred behavior

Included: byte-input strategy, library origin/version, geometry-message decisions,
missing project-config geometry admission, current-preset use, model/config retention
for the cited branches, web choice and messages, and a subsequent normal slice.

Published overlay is deferred: Ares currently has no published-project metadata or
consumer path. Textures are absent and texture warnings are deferred. This slice
does not implement unrelated newer-version warning dialogs, migration consent UI,
new config option semantics, AMS/grouping variants or a replacement slicing pipeline.
The existing adjacent behavior is not silently reclassified as geometry to avoid
implementing it. Any newly observed upstream distinction is recorded against its
owning source before extending this boundary.

## Verification boundaries

Only synthetic repository-derived archives are used. Native outputs are generated
at test runtime, never committed as observations, expected snapshots or fixed
counts. The observer source and build recipe belong to
`tools/chain-probe/three-mf-import.cpp` and `three-mf-import.nix`; the recipe fixes
upstream source revision and content hash. The observer links the official
OrcaSlicer 2.5.0 libslic3r at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`
without GUI execution. Set `ARES_ORCA_THREE_MF_IMPORT_BIN` to the absolute path
of the prebuilt observer. The CLI parity runner checks its source pin and never
builds it during tests. Pure core request/lifecycle contracts do not need the observer.

The library observer calls `Model::read_from_archive` with the exact requested raw
mask. Runtime comparisons use returned origin/version/global config, model names,
object/volume config, matrices and actual returned f32 vertex/u32 index arrays.
Canonical mesh bytes are derived from those returned arrays, never inferred from
input meshes. Cache identity binds the observer/recipe, input bytes, mask and
arguments; cached output integrity is checked before reuse. Build/setup failure is
not a model rejection, successful empty models are not rejected merely for being
empty, and failed attempts retain their real status and output.

CLI-observable load/result/export/slice behavior uses the incumbent Native CLI
runner and content cache. Its first-file mask29 and subsequent-file mask5 are not
the exact library project30/geometry4 requests. CLI results cannot establish the
GUI decision chain or unmodified archive-return config. Exact masks and pre-refresh
raw model data require the library observer; Ares effective-decision/message and
selection validation remain separately source-cited API policy.

Whole-output slicing uses the existing comparator and only its generator-line
normalization. The default-prisms bottom_color_penetration_layers difference
between Native selected-system-process slicing and plain Ares without refresh is
a caller-context difference, not a new default to port here. With the existing
catalog and from_project entry, both modes match the saved Native whole output
(as independently verified); no default change belongs to this slice. A separate
geometry control differs in empty filament_ids footer representation; that
observation has no established clean-main attribution or byte-equivalence claim.

Playwright verifies notices, drop choice/cancel, preset selection, model visibility,
held-model settings changes and slice/export, retaining screenshots and G-code.
Rust checks use nextest, rustfmt, all-targets Clippy and WASM compilation. Modified
Rust modules stay within400 LOC. Linux/browser checks do not establish executed
Windows/macOS behavior or Native GUI/Xvfb proof.
