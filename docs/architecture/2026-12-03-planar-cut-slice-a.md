# Planar Cut Slice A specification

## Decision and scope

Slice A targets the object-action chain based at
`5a21929caf015c878eef2d81aac7e4c0eb0e5133` or later. The
cut boundary is limited to the core geometry, project/session adapter, typed
WASM request, and chain-probe oracle described below; the existing Lay on Face
and Auto Orient commits remain outside this change.

This specification covers only:

1. the pure Rust equivalent of Orca's horizontal `cut_mesh`;
2. the narrow `Cut::perform_with_plane` project/session adapter for one full
   solid instance;
3. the typed WASM/session request;
4. a pinned Orca chain-probe oracle that cuts and slices a synthetic 3MF using
   stock presets.

Slice B is explicitly separate: Web cut-plane gizmo rendering and dragging,
toolbar/gizmo activation, keep-upper/lower controls, busy/error UI, and one-step
Web undo. Slice A must not add Web toolbar behavior or Cut UI.

## Oracle constraint

The ordinary Native CLI is **not** a Cut oracle. At the pinned Orca revision,
`OrcaSlicer/src/OrcaSlicer.cpp:5164-5166` handles `cut`, `cut_x`, and `cut_y`
by printing `Cut operation is not supported yet` and returning
`CLI_INVALID_PARAMS`. No acceptance criterion may invoke `--cut` or interpret
that refusal as a geometry result.

The authoritative Native witness is therefore a standalone chain probe built
against the pinned Orca source. It must call the same `libslic3r` implementation
that the GUI calls, then slice the resulting model:

- `OrcaSlicer/src/libslic3r/TriangleMeshSlicer.cpp:2462-2640` —
  `cut_mesh`;
- `OrcaSlicer/src/libslic3r/CutUtils.hpp:17-71` — `Cut` and
  `ModelObjectCutAttribute` contract;
- `OrcaSlicer/src/libslic3r/CutUtils.cpp:42-98,193-215` — transform to cut
  space, invoke `cut_mesh`, add selected result meshes, and preserve model
  volume semantics;
- `OrcaSlicer/src/libslic3r/CutUtils.cpp:316-416` —
  `Cut::perform_with_plane` cloning, per-volume processing, post-processing,
  and result finalization;
- `OrcaSlicer/src/libslic3r/Print.hpp:1080-1089` and
  `Print.cpp:3266-...` — apply/process/export the cut result to G-code.

## Upstream behavior to port

### Geometry: `cut_mesh`

Port the horizontal plane operation as a pure, rendering-neutral Rust
function. Its input is a validated indexed triangle mesh in cut-plane space
and a scalar `z`; its output is optional upper and lower indexed meshes.

The port must preserve the upstream behavior rather than implement a generic
new boolean operation:

- classify triangles against the plane with the upstream equality/epsilon
  behavior;
- retain above/below triangles in the corresponding result;
- split crossing triangles and interpolate new vertices on the plane;
- reuse shared edge intersections consistently, including vertices already on
  the plane;
- preserve each result's winding, including the left-handed transform handling
  performed before `cut_mesh` by `process_volume_cut`;
- collect the upper/lower section lines and triangulate caps with the default
  `triangulate_caps = true` behavior;
- return closed result meshes for a closed input prism;
- preserve deterministic vertex/triangle insertion order where it is visible in
  the probe mesh digest and downstream G-code.

The Ares implementation belongs in a geometry-owned module such as
`crates/ares-core/src/geometry/cut_mesh.rs`. It may reuse existing topology,
intersection-line, loop, and 2-D tessellation code only where the resulting
ordering and cap semantics remain equivalent. The existing
`crates/ares-core/src/mesh_slicer.rs` is a source of reusable intersection
machinery, not an implementation of this contract: it currently emits
cross-section lines and does not produce closed upper/lower meshes.

### Project adapter: `Cut::perform_with_plane`

Add a narrow `ares-core` Plater/session operation equivalent to the planar arm
of `Slic3r::Cut`:

- target one object and one full instance, with one solid `MODEL_PART` volume
  for Slice A;
- accept a horizontal plane in the project/bed coordinate convention used by
  the session API, plus `keep_upper` and `keep_lower`;
- reject the no-result policy before mutation;
- construct the cut matrix in the same order as Orca's
  `GLGizmoCut3D::get_cut_matrix` (`GLGizmoCut.cpp:3508-3520`); for the
  horizontal first slice this is a translation from the selected plane to the
  selected instance frame;
- transform the volume mesh into cut space as
  `inverse_cut_matrix * instance_matrix * volume_matrix`, matching
  `CutUtils.cpp:78-98`;
- invoke the pure `cut_mesh` operation at cut-space `z = 0`;
- construct one result object for each retained half, carrying the source
  object's relevant metadata, volume settings/material identity, and plate
  membership according to the existing project model rules;
- apply the cut matrix back to result volume geometry/transforms;
- apply the same placement flags as the probe below: the requested keep flags
  plus `PlaceOnCutUpper`; no flip or lower-face placement;
- remove the source object and atomically install the result objects following
  `Plater::apply_cut_object_to_model` (`Plater.cpp:19480-19508`). Its
  `load_model_objects(new_objects, false, false)` defaults `auto_drop` to
  `true` and calls `ModelObject::ensure_on_bed(false)` (`Model.cpp:1896`):
  drop each retained piece to bed Z = 0, preserve its XY placement, and do
  not arrange or separate the pieces;
- expose those final objects to the session scene and the public slice API
  without applying placement again during slicing.

Slice A intentionally uses a one-object/one-instance synthetic witness. The
full GUI eligibility rule and multi-instance selection behavior remain Slice B
work unless a source-compatible project case requires an explicit adapter
extension. Do not port connectors, modifiers, negative volumes, cut IDs,
painting remap, contour selection, groove/dovetail, or `KeepAsParts` in this
slice. Those behaviors are in `CutUtils.cpp:101-191,468-779` and require
separate model semantics.

The session-facing API should be typed and atomic, for example an operation
with the semantic fields `{object, instance, z, keepUpper, keepLower}`. The
final Rust/WASM names may follow the existing `PlaterSession` conventions, but
must not expose raw mesh mutation or require the browser to perform clipping.
An unsuccessful cut must leave the session unchanged and return the existing
`SliceError` transport.

## Chain-probe oracle

Add these source-controlled probe files under `tools/chain-probe/`:

- `cut-plane.nix` — pinned Orca v2.5.0 build recipe, following
  `three-mf-import.nix`'s immutable source/hash/resource pattern;
- `cut-plane.cpp` — standalone C++ probe linked to `libslic3r`;
- `cut-plane.patch` — only the minimal build/injection patch needed to add the
  executable and avoid unrelated GUI/CAD targets.

The probe is not a replacement CLI feature and must not modify the pinned
`OrcaSlicer.cpp` Cut refusal. It should accept a generated synthetic 3MF,
resources/data directories, a keep policy (`upper`, `lower`, or `both`), and an
output directory or manifest path. Its protocol must include:

- source pin and probe schema;
- input archive hash and keep policy;
- the selected object/instance and plane definition;
- result object/volume counts;
- per-result mesh vertex/triangle counts and a stable mesh digest;
- G-code output path/hash and any process status/error;
- enough JSON receipt data to prove the probe used `Cut::perform_with_plane`,
  not the unsupported CLI path.

The probe's execution sequence is:

1. Load the synthetic archive through the normal model/archive route and the
   pinned Orca resources/stock preset data, using the same isolated HOME/XDG
   setup as the existing `three-mf-import` observer.
2. Build the cut matrix for a horizontal plane through the synthetic solid.
3. Run `Cut::perform_with_plane()` with `PlaceOnCutUpper` and `KeepUpper`
   (`upper`), `KeepLower` (`lower`), or both keep flags (`both`).
   `PlaceOnCutUpper` matches `m_place_on_cut_upper = true` in
   `GLGizmoCut.hpp:128`. Do not set `PlaceOnCutLower`, either flip flag,
   `KeepAsParts`, or the deferred painting/connector/cut-metadata flags.
4. Replace the source object with the returned objects, preserving the
   model's plate/config context. Run `ensure_on_bed(false)` on each installed
   object as in `load_model_objects`. Do not arrange or separate them in XY.
5. Run the normal FFF `Print::apply`, `Print::process`, and G-code export path
   on the resulting model and stock preset configuration.
6. Write one manifest plus the G-code artifact for the selected policy.

The fixture generator/driver must create one closed, asymmetric rectangular
solid with a plane strictly through its interior and no input face coplanar
with the plane. It must use stock printer/process/filament preset values and
must be usable by both the probe and the Ares public session path. The driver
runs the same input independently for `upper`, `lower`, and `both`; it must not
use the unsupported `--cut` CLI option.

The comparison is an end-to-end geometry/application witness, not a direct
Rust-to-C++ mesh unit comparison:

- Native reference: chain probe cuts and slices the synthetic 3MF;
- Ares: public `PlaterSession`/WASM request performs the same policy, then the
  existing public session slice API produces G-code;
- compare the resulting model/result manifest fields, closed-half invariants,
  and ordered G-code after only the repository's established generator-banner
  normalization when Native exports G-code. If Native rejects the overlapping
  `both` layout, compare the public slice rejection instead;
- retain the input, probe manifest, Native G-code, Ares G-code, command,
  status, and stderr artifacts for each policy.

A passing probe must demonstrate that `upper` and `lower` each produce and
slice one nonempty closed half, and `both` installs both halves at bed Z = 0
without XY separation. Use Native's actual slice outcome for the overlapping
`both` layout, including warnings, rather than assuming success or adding a
placement step. G-code parity must show matching slice coordinates; mesh
counts alone are insufficient.

## Oracle image and CI wiring

The probe must be a first-class oracle variant, not an ad hoc local binary.
The implementation slice must update all of these surfaces together:

1. `scripts/ci/build-oracle.sh`: accept `cut-plane` and build
   `tools/chain-probe/cut-plane.nix`.
2. `scripts/ci/oracle-variant-key.sh`: add `cut-plane` to the accepted variant
   list. The existing `git ls-files -- tools/chain-probe/` digest then
   invalidates the cache when the probe source/recipe changes.
3. `scripts/ci/oracle-image.sh`:
   - include `cut-plane.nix`, `cut-plane.patch`, and `cut-plane.cpp` in the
     image tag source list;
   - include `cut-plane` in the staged closure roots and hard-link/dedup lists
     where applicable;
   - validate the executable, package resource directory, source pin, and
     checksums in the staged manifest, analogous to the `three-mf-import`
     block.
4. `.github/workflows/oracles-build.yml`:
   - add `cut-plane` to the variant-key loop and build matrix;
   - add cache restore, custom-path import, and Nix closure handling;
   - include it in the generated `variants.json` and package-image import loop.
5. `scripts/ci/restore-oracles.sh`: publish an absolute verified
   `ARES_ORCA_CUT_PLANE_BIN` path for the Native/browser parity environments,
   with a source-pin/checksum failure treated as setup failure rather than a
   skipped behavioral case.
6. The chain-probe runner/driver must include the probe source, recipe, binary,
   input, and resources in its cache identity, following
   `crates/ares-cli/tests/orca_parity/runner/cache/three_mf_import.rs`.

The probe variant is an upstream-source oracle and must be built with the
pinned Orca revision. If a seeded lane consumes the same image, its receipt
must still identify the exact probe source pin and binary; it must not be
reported as a CLI `--cut` result.

## Verification contract for Slice A

Slice A verification is public-API E2E only. The observable path is
`PlaterSession`/WASM request -> replacement scene -> public session slice ->
G-code, compared with the pinned chain-probe result. There are no unit tests of
`cut_mesh` internals. Shared cut vertices and closed caps are proven through
the resulting sliced output and the Native/Ares comparison, not by asserting
private geometry implementation details.

### Public session and WASM E2E

Use one shared synthetic input and each of `upper`, `lower`, and `both`:

- the typed request reaches the session operation and returns the replacement
  scene rather than the deleted source;
- the public session slice observes the cut result at the same coordinates as
  Native and matches its slice outcome for each policy;
- upper-only and lower-only each produce a nonempty sliced half; both keeps
  both halves and matches what Native does with their overlap;
- sliced output demonstrates an interior closed cut boundary and consistent
  shared-edge handling through matching Native probe output;
- final XY placement, bed drop, metadata, plate membership, and slice
  coordinates match the Native operation;
- invalid object/instance, no-result policy, unsupported multi-volume input,
  and malformed requests leave the public session unchanged;
- no browser-side mesh algorithm is involved.

### Native chain-probe parity

Run the chain probe for `upper`, `lower`, and `both`, comparing Ares public
session output against the probe output. Record exact commands, source pin,
probe/binary hashes, fixture hash, profile selection, G-code hashes, and
retained artifacts. A missing probe binary, missing resources, or unsupported
CLI invocation is **NOT EXECUTED**, never a behavioral pass or failure.

### Static and CI checks

Run focused Rust/WASM build and API checks, formatting/lint checks, the
chain-probe build, and the oracle-image variant-key/staging checks. These are
supporting checks; behavioral acceptance remains the public API E2E comparison.
The literal Native `--cut` CLI route is expected to remain unsupported and must
not be changed as part of Slice A.

A new `cut-plane` oracle variant requires an oracle-image rebuild and a pinned
published image digest before CI can execute the parity cases. The image
rebuild/digest publication is the final commit of the Slice A chain; the
coordinator dispatches `oracles-build` after that commit.

## Explicitly deferred to Slice B or later

- Cut toolbar/gizmo activation and `C` behavior;
- cut-plane rendering, drag/rotation, flip and place-on-cut controls (as
  distinct from the fixed Slice A placement policy), and Web eligibility UI;
- Web busy/error state and one-step undo snapshot;
- arbitrary angled planes in the browser workflow;
- Cut to parts, contour selection, connectors, tongue-and-groove/dovetail;
- modifier/negative-volume routing, connector metadata, cut IDs, painting
  preservation/remapping, non-manifold repair UI, and multi-instance GUI
  semantics;
- exposing a new Native `--cut` CLI option.

Slice A is complete only when the core/session/WASM operation and the
chain-probe-to-G-code witness are both proven. A probe that merely returns
mesh JSON without slicing does not satisfy this specification.
