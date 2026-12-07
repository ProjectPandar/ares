# Planar Cut: complete oriented Plug admission

Ares base: `fb6ffb6bfb9f573e2c34e84d46ea6e71d19d11a7`.
OrcaSlicer v2.5.0: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
This supersedes the remaining Plug admission exclusions in the
[framed Square Plug slice](2026-12-07-planar-cut-framed-square-plug.md).

## Upstream contract

`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:3771–3785` initializes Plug meshes for
both styles and every enumerated shape: the exclusions in that loop apply
only to Dowel or Snap. `get_connector_mesh` (`:4070–4101`) selects the sector
count by shape, then a cylinder for Prism or a frustum for Frustum. Square
has four sectors and Circle has 360. `src/libslic3r/TriangleMesh.cpp:936–1021`
uses the same cap and ring indexing for the two styles, with half the
bottom radius at the Frustum's top ring. Neither shape nor style depends
on the frame rotation. `GLGizmoCut.cpp:3479–3518,4104–4123` aligns the
component to the cut frame and applies the connector dimensions; the
rotation stays in the component transform, not the local mesh.

`Cut::perform_with_plane` (`src/libslic3r/CutUtils.cpp:316–367`) dispatches
connector volumes in encounter order. `process_connector_cut` (`:100–136`)
copies a Plug's authored mesh and transform, leaving the upper copy
negative and changing the lower copy to a model part. It has no Plug
shape, style, or frame-angle exclusion. `apply_tolerance` (`:28–57`)
expands and shifts the upper copy along the connector frame, including the
existing `0.05 mm` overlap. This is the Native cut boundary, not a claim
that interactive GUI placement or collision checks always succeed.

## Ares runtime boundary

`PlaterSession.cut(object, instance, frame, { connectors })` admits each
Plug with any existing `CutPlugShape` (`Circle` or `Square`) and
`CutPlugStyle` (`Prism` or `Frustum`) on any otherwise valid cut frame.
There is no shape/style/frame filter, including for horizontal frames
with or without yaw. This applies per entry in the ordered list; it adds
no singleton constraint and no new shape or style.

- In `crates/ares-core/src/plater/cut/one_sided.rs:81–123,199–217`, remove
  the temporary Plug admission table and Plug-only identity check. The
  Plug arm still calls the existing `validate_one_sided` with the Plug's
  dimensions. Keep the horizontal normal check for multi-entry Snap
  rejection; keep all Snap and Dowel semantics unchanged.
- Keep the finite XYZ, positive radius/depth, nonnegative tolerance and
  finite expanded-dimension checks. Keep proper orthonormal frames and
  the `1e-9 mm` on-plane check (`crates/ares-core/src/plater/cut.rs:55–93`),
  target and option exclusions, and atomic installation. Invalid requests
  still leave the scene unchanged.
- `crates/ares-core/src/project/domain/cut/one_sided.rs:15–30,165–174`
  already uses `plug_profile` for the framed geometry: the existing
  sector count and style-selected top radius (`1.0` for Prism, `0.5` for
  Frustum) are sufficient. Keep those profiles, component transforms,
  tolerance handling, placement, and family/archive handling unchanged.
- Keep the frame-bearing WASM transport
  (`crates/ares-wasm/src/plater/transform/cut.rs:26–38,69–97`), numeric-Z
  behavior, and archive schema. The exported TypeScript declarations
  remain out of scope; the witnesses exercise runtime admission.

The slice retains the existing supported object/instance and keep/placement
rules. Other Plug shapes, additional connector-local spin, GUI authoring
or collision behavior, alternative placement modes, multiple solids or
instances, recutting, and assembled overlapping slicing are deferred.

## Six witnesses and existing controls

Use `tests/parity/planar-cut/cut-frustum.3mf`, one solid and one instance,
frame center `[135.5,136,5]` mm, one Plug of radius/depth `1.5/1.5` mm,
radial/height tolerances `0.25/0.5` mm, and zero connector-local spin.
Keep both halves, with upper Place on Cut and lower Keep Orientation.
All witnesses use the explicit XYZ and frame-bearing ordered `connectors`
request, never the numeric-Z overload.

| Native-positive witness | Rotation degrees `[X,Y,Z]` | Connector XYZ (mm) |
|---|---|---|
| Tilted Circle/Frustum | `[0,12,0]` | `[136.75,135,4.734304297912472]` |
| Yawed horizontal Square/Prism | `[0,0,12]` | `[136.75,135,5]` |
| Identity horizontal Square/Frustum | `[0,0,0]` | `[136.75,135,5]` |
| Yawed horizontal Square/Frustum | `[0,0,12]` | `[136.75,135,5]` |
| Identity horizontal Circle/Frustum | `[0,0,0]` | `[136.75,135,5]` |
| Yawed horizontal Circle/Frustum | `[0,0,12]` | `[136.75,135,5]` |

Native accepted all six in both lanes with `[2,2]` volumes. Each family
has a nonzero shared cut ID, checksum `2`, connector count `1`, and one
ordinal-1/type-0 binding per half with the input tolerances. The indexed
local mesh has `722v/1440t` for Circle/Frustum and `10v/16t` for either
Square style. Yawed profiles retain the local mesh but differ from
identity in the component transforms and isolated streams; use a
separate exact Native receipt for each row.

Use one parametrized Playwright spec with the existing framed-family
harness rather than separate specs or duplicate variants for each row.
Reuse the accepted tilted Circle/Prism, tilted Square/Prism, tilted
Square/Frustum, and identity Square/Prism Plug tests as the focused
controls; do not duplicate them. Keep the existing numeric-Z, Dowel,
Snap and ordered-list tests intact as regressions.

## Verification and phase gates

- Failing first, run each exact Native request in both official and seeded
  lanes before its Ares assertion. On the spec base expect six failures
  at `an oriented cut needs round prismatic plugs`, each after Native
  acceptance, and four passing controls per lane. Assert full scene
  equality and byte-identical Ares Save Project output after rejection.
  A missing reference or an unrelated error is not a valid first failure.
- After implementation, run the same cases unmodified: six F→P and four
  P→P in each lane. Compare ordered live and first-save geometry to
  Native `objects`, including indexed mesh hashes, transforms, types,
  placement and plate membership. Compare reopen/resave against
  `reopened_objects`, and check each archive's family ID retention and
  bindings through Ares resave and Native readback. Do not compare ZIP
  bytes or separately allocated family IDs across engines.
- Isolate each member of the Ares-authored project. Compare full Ares and
  Native archive-replay G-code against the corresponding independently
  Native-authored member in both lanes, using only the existing
  generator/timestamp normalization. Keep the prior tilted connector
  regressions passing.

Keep the spec-only, failing-tests-only and source-only commits separate.
PR and Merge Queue CI run the full suite.
