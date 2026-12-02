# Web Auto Orient boundary and delivery spec

Status: accepted premise; implementation is gated on coordinator approval of the
failing-first tests.

Upstream: OrcaSlicer
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Accepted Ares base: `9bdc9b802872a777950159d4a3db604d942e551e`.
Current implementation tip: `5a21929caf015c878eef2d81aac7e4c0eb0e5133`.

## Boundary correction

Ares has no `libslic3r/Orient.cpp` or C++ model/mesh implementation to invoke.
The accepted tree does contain a portable Rust AutoOrienter and an Ares CLI
`--orient` action from the earlier core/CLI port. That code is the reusable
starting point, not a Web API and not evidence that the Web project/instance
path has all of Orca's semantics.

This slice therefore has two explicit layers:

1. **Core parity and project adaptation.** Reuse the existing Rust AutoOrienter.
   Any missing 3-D geometry, normal, candidate ordering, transform-space, or
   project/instance application behavior belongs in `ares-core`; no heuristic
   may be implemented in TypeScript.
2. **WASM/session and Web action integration.** Expose a typed operation to the
   existing Plater session, then implement the toolbar, Q/Shift+Q dispatch,
   source eligibility, and one undoable action in Web.

No GUI wiring starts until the CLI witness in both Native lanes passes.

## Upstream contract

| Source | Anchors | Contract |
| --- | --- | --- |
| `OrcaSlicer/src/libslic3r/Orient.hpp` | `34–56`, `59–106`, `117–125` | `OrientMesh`, `OrientParams`, result fields, batch/object/instance overloads, and the separate cooling operation. |
| `OrcaSlicer/src/libslic3r/Orient.cpp` | `78–572` | AutoOrienter preprocessing, 3-D hull statistics, normal grouping, candidates, projections, features, scoring, upright preference, and cooling-direction search. |
| `OrcaSlicer/src/libslic3r/Orient.cpp` | `574–609`, `613–649` | Batch result adaptation plus object and instance application. The object overload grounds; the instance overload preserves instance semantics. |
| `OrcaSlicer/src/libslic3r/TriangleMesh.cpp` / `.hpp` | `1358–1447`, `1625–1632`; `.hpp:349–354` | Three-dimensional hull, facet winding/normals, and mesh data consumed by AutoOrienter. |
| `OrcaSlicer/src/libslic3r/Geometry.cpp` | `405–424` | Quaternion/axis-angle rotation between vectors and Euler extraction. |
| `OrcaSlicer/src/slic3r/GUI/GLCanvas3D.cpp` | `4234–4241` | `Shortcut::Orient` and `Shortcut::OrientPlate` event dispatch. |
| `OrcaSlicer/src/slic3r/GUI/GLCanvas3D.cpp` | `7578–7605`, `7698` | Toolbar `orient` item, `can_arrange()` gate, callback, and tooltip text. |
| `OrcaSlicer/src/slic3r/GUI/Shortcuts.cpp` | `97–98` | `Q` for all/selected objects; `Shift+Q` for all objects on the current plate. |
| `OrcaSlicer/src/slic3r/GUI/Plater.cpp` | `8095–8102`, `14548–14554` | Event-to-job routing and the named `Orient` undo snapshot. |
| `OrcaSlicer/src/slic3r/GUI/Jobs/OrientJob.cpp` | `54–170`, `214–269` | Selection/current-plate preparation, locked-plate handling, job parameters, orientation, and finalization. |
| `OrcaSlicer/src/libslic3r/PrintConfig.cpp` / `src/OrcaSlicer.cpp` | `12972–12976`; `4973–5003`, `5271–5288` | Integer `--orient` action and application before slicing. |

## Ares destinations

The core destination is the existing public plater module:

- `crates/ares-core/src/plater/auto_orient.rs`
- `crates/ares-core/src/plater/auto_orient/{mesh,candidates,score,cooling,project,types}.rs`
- `crates/ares-core/src/geometry/quickhull.rs`
- `crates/ares-core/src/geometry/mesh_normals.rs`
- `crates/ares-core/src/plater/eigen.rs`

The existing public functions are `auto_orient`, `auto_orient_mesh`,
`auto_orient_object`, and `auto_orient_instance`. Before adding a Web method,
verify the project adapter's mesh coordinate space, transformed model-part
aggregation, reflection/winding behavior, instance transform order, and bed
placement against the upstream overload being represented. If a shared batch
operation is needed, add it beside these APIs rather than repeatedly invoking
an instance operation from Web.

The WASM/session destination is the existing Plater protocol:

- `crates/ares-core/src/plater/session.rs` and `crates/ares-core/src/plater/edits.rs`
- `crates/ares-wasm/src/plater.rs` and its transform/request adapter
- `web/packages/ares-wasm-js/src/platerSession.ts`, `protocol.ts`, `types.ts`,
  and `worker.ts`
- Web state/action files and `web/app/src/viewport/PlaterToolbar.tsx` /
  `ViewportView.tsx`

Core owns validated geometry and deterministic transform results. WASM owns
serialization and the session operation. Web owns selection scope, current
plate, keyboard policy, toolbar state, busy/error display, and action-level
undo. No renderer, browser object, shortcut, or filesystem behavior enters
core.

## CLI-first parity gate

The first test change is a Native/Ares CLI witness, before any toolbar,
shortcut, WASM, or Web source change. It must use a saved project (`.3mf`) and
the same transformed project/model path consumed by the Plater session, not a
TypeScript-only fixture or a raw mesh shortcut.

For each of the **official** and **seeded** Native lanes, the witness will:

1. create a fresh artifact root and record the input project hash;
2. run Native with `--debug 2 --orient 1 --slice <plate> --outputdir <dir>
   <project.3mf>`;
3. run Ares with `slice --orient 1` on the same project route;
4. compare the complete ordered output after the repository's existing
   generator-line normalization, with no new broad tolerance;
5. record the Native/Ares exit status, input hash, output hashes, and first
   difference if the comparison fails.

The existing witness in
`crates/ares-cli/tests/orca_parity/auto_orientation.rs:45–140` is the starting
point. Extend it only if it does not exercise the project transform path that
Web opens. Keep the existing absent/`0`/`1`/other-integer controls and the
asymmetric and antiparallel meshes. A fresh `ARES_ENUM_ARTIFACTS` root is
required for every lane; enum setup failure is **NOT EXECUTED**, not a parity
failure. CPU and artifact isolation follow the established parity procedure.

This gate proves the core geometry and CLI project adapter before GUI code is
changed. It does not prove toolbar state, keyboard dispatch, locked plates, or
undo; those are later Web tests.

## GUI semantics

### Toolbar

The Web item currently mirrors Orca's labels but is disabled. It will use the
same text as the source:

- `Auto orient all/selected objects [Q]`
- `Auto orient all objects on current plate [Shift+Q]`

The enabled state follows the source `can_arrange()` gate and the selected
operation's source scope. It must reject an empty project, an active conflicting
job, and a locked current plate for the plate action. It must not copy Lay on
Face's single-full-instance eligibility: Auto Orient is an object/plate action.
The exact selected-object fallback is taken from `OrientJob::prepare_selected`;
when selection is empty, Q orients the source-defined all-object scope.

### Shortcuts

- `Q` dispatches the all/selected action.
- `Shift+Q` dispatches the current-plate action.
- Modifier handling follows the existing Web `isShortcut`/`cmdDown` policy and
  does not fire while a conflicting gizmo, slice, or Auto Orient operation is
  active.
- The action is a single worker request and a single user-visible undo step,
  even when it orients multiple objects. The snapshot is taken before the
  transform request, matching `Plater::orient()`.

### Placement and result

The returned orientation is applied through the core project/instance adapter,
then the normal plater layout is refreshed. Do not add centering, arrangement,
scaling, or a second drop rule. Preserve the distinction between the object
application path (`ensure_on_bed`) and the instance application path. Errors
remain typed through the existing session boundary and are rendered by Web.

## Included

- CLI Native/Ares project-path parity in official and seeded lanes, first.
- Reuse and, only where proven necessary, correction of the existing Rust
  AutoOrienter and its 3-D geometry/project adapter.
- Typed WASM/session operation for the Web scope.
- Toolbar eligibility and source tooltip.
- Q and Shift+Q actions, selection/current-plate semantics, locked-plate gate,
  one undo snapshot, bed/layout refresh, and focused browser coverage.
- Core direct coverage for deterministic output and any new adapter behavior.

## Deferred

- A separate `orient_for_cooling` command or cooling UI.
- New orientation heuristics, user-tunable weights, or nondefault parameter UI.
- Native GUI progress percentage and cancellation parity beyond a Web
  busy/error state.
- New CLI flags or changes to the already exposed `--orient` integer contract.
- Arrangement/nesting, centering, scaling, Lay on Face, Cut, model repair, and
  unrelated toolbar gaps.
- Flushing-volumes dialog work, its recalculation chain, and B2 stored-matrix
  work.

## Dedupe

- `briefs/web-toolbar-align.md` identifies Auto Orient as a disabled Web item
  with no Web API. This spec addresses that gap; toolbar alignment itself is
  already landed.
- `inbox/prepare-viewport-gui-parity-audit.md` distinguishes Auto Orient from
  Arrange's automatic rotation and records that Web is disabled despite core
  orientation functions. This spec follows that boundary.
- `inbox/web-queue-audit.md` treats Lay on Face and the remaining toolbar work
  as separate items. Auto Orient does not reuse Lay on Face candidate or
  single-instance eligibility rules.
- `origin/w1/auto-orient-spec-250` and
  `origin/w1/auto-orient-spec-250-b57r3f` contain the prior core/CLI
  AutoOrienter line. Their architecture spec explicitly defers browser buttons,
  Web state transport, and viewer integration; this slice reuses rather than
  duplicates that work.
- The accepted Lay on Face tip `5a21929ca` is adjacent but non-overlapping.
  It owns face candidates and one-instance face placement; this slice owns
  heuristic object/plate orientation.
- The flushing-dialog chain and B2 remain separate and are not dependencies.

## Test and implementation order after GO

1. Commit the CLI witness tests and run the genuine RED against the missing or
   incomplete project-path behavior.
2. Implement/fix only the core geometry/project adapter required by that RED,
   then prove official and seeded Native parity.
3. Add WASM/session tests and implementation.
4. Add toolbar/shortcut/eligibility/undo browser tests and implementation.
5. Run focused checks, then the required fresh-artifact browser lane on port
   `4216`; do not add configurable port plumbing.

No tests or implementation are part of this spec commit. Await coordinator GO
before creating the failing-first test commit.
