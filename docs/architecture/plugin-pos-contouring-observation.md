# Observe Z-contoured extrusion paths

## Source boundary

References are to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

- `src/libslic3r/Print.cpp:3419–3423,3500–3506`, `Print::process`, calls `posContouring`
  after a print object's `contour_z()` completes and before support. It does not call the
  hook for objects that did not need contouring or had already completed the step.
- `src/libslic3r/PrintObject.cpp:860–916`, `PrintObject::need_z_contouring` and `contour_z`,
  selects an object when any printing region enables ZAA. It joins the layer work before
  marking the step done and skips the first layer to avoid build-plate collision.
- `src/libslic3r/ContourZ.cpp:162–252`, `Layer::make_contour_z` and its entity traversal,
  processes eligible wall and fill paths in enabled regions, including eligible ironing
  paths. `src/slic3r/plugin/host/PluginHostSlicing.cpp:171–196,248–259` exposes extrusion
  paths read-only. This slice observes the transformed leaves, not the entire extrusion tree.

The [core seam specification](plugin-p1-core-seam.md#hook-placement-and-payloads) lists
`Contouring` as a read-only wall/fill view. The writable ideas in the
[hook catalog](../plugin-system.md#slicing-steps) are not part of this slice.
[ARD-0112](ard-0112-plugin-host.md#decisions) decisions 1, 4 and 6 govern the single core
interface, deterministic selection order and byte-identical inactive output.

## Hook contract

Add `HookInput::Contouring` to `crates/ares-core/src/plugin.rs`. The typed input identifies
one print object and borrows only the wall and fill paths that the existing producer marked
`z_contoured`. Eligible but unchanged geometry, ordinary planar paths, and support paths
are excluded. Preserve the existing owning region, layer, role and path point order. Expose
paths in layer order with the stored collection, entity and leaf traversal order within the
wall and fill collections. This is producer order, not final toolpath execution order.

The callback-lifetime view provides the coordinate scale in millimeters per integer unit,
nominal print Z and layer height, role, bead dimensions and volume per length. Samples use
object-local integer X and Y; the third component is a signed Z **offset** from nominal
print Z, not absolute Z or a placement transform. Bead fields report the stored paths, not
slope-dependent flow calculated later by G-code emission.

Dispatch serially in stable print-object order and in configured capability order for each
object, after any selected `Ironing` callbacks. Placed copies of the same print object do not
get separate callbacks. A completed contouring step with no changed leaves delivers an
empty view. An object for which the contouring stage did not run delivers no callback; do
not use path count as a proxy for step participation. Only `HookEdit::Unchanged` is valid.
A different edit, callback error or cancellation aborts the slice before publishing G-code.

## Rust destination and inactive path

At base `26f0857eb`, `crates/ares-core/src/project_slice/contour_z.rs::prepare` mutates the
wall and fill collections in `PreparedPostFillEntities`. `contour_z/entities.rs` marks
transformed leaves as `z_contoured` and retains ownership through perimeter and fill
collection ranges. `contour_z/path.rs::contour` produces the stored XYZ samples. These
structures carry the existing Rust representation of the upstream post-contouring result.

Replace the generic `Contouring` event in `project_slice.rs::slice_plate_to_sink` with typed
dispatch after `contour_z::prepare` and before support necessity/generation, island ordering
and export simplification. Use the stage's existing `zaa_enabled` participation rule, not new
geometry conditions. Walk the existing collection ranges rather than reconstructing output
from G-code. Check selection before walking paths or allocating any view. With no attachment,
an empty selection, or a selection without `Contouring`, keep the current contouring and
export paths, with byte-identical output and no projection.

This slice does not change the contouring algorithm, producer scheduling, region decisions,
first-layer skip, belt admission, support, or motion. It does not grant path edits or general
per-path Z overrides, add a hosted representation, or retain a checkpoint.

## Test-first sequence and acceptance checks

1. Commit a test-only public-API runtime witness against the existing generic event. On the
   exact staged tree, run `cargo test --no-run` and core all-target Clippy with `-D warnings`
   before each test commit. Run the committed witness in both official and seeded nextest
   profiles; it must fail at runtime because the view is not dispatched, not at compilation.
2. If direct typed assertions require the new public type to compile, follow the accepted
   `posIroning` sequence: inert declaration only (Clippy clean, variant never constructed,
   unchanged G-code bytes), then tests-only typed assertions, then a committed runtime RED
   in both profiles. Commit the dispatch separately, with no test edits in that commit.
3. Use a deterministic sloped-roof project based on the fixture strategy in
   `crates/ares-cli/tests/orca_parity/runner/compatible_regions/zaa_contour_z.rs`. Check
   transformed wall and top-fill paths, nonplanar samples and owning region/layer, no
   first-layer paths, and nonplanar extrusion retained in export. Cover configured order,
   `Ironing` before `Contouring`, shared placements, stage-off silence, a completed empty
   view, and rejection of non-`Unchanged` edits with no sink writes.
4. Compare complete fixed-metadata exports against `26f0857eb` by `cmp` and SHA-256 for
   ZAA on/off, unattached projects that name plugins, attached empty selection, and
   `Unchanged` with `Contouring` alone and alongside `Ironing`. Keep generated output and
   hashes outside the repo. Run plugin integrations and strict official/seeded sloped-roof
   Native controls. If shared contouring production code changes, also run paired non-belt
   contouring/ZAA parity on base and tip, with pinned resources, fresh enum directories,
   exact case-name comparison, and zero pass-to-fail transitions. Run formatting, both
   workspace Clippy modes and the WASM target check. Plugin-active output makes no Native
   parity claim.
