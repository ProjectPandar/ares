# Explicit bed lift and Auto Orient selection for a direct STL

Accept `--ensure-on-bed`, `--ensure-on-bed=0`, and `--orient 2` on
`ares --slice 0 --outputdir DIR` with one positional STL and explicit
`--load-settings` and `--load-filaments`. A true bed-lift flag brings the
object's minimum Z to zero after transforms, orientation, and placement.
Explicit false and omission preserve the resulting pose. `--orient 2` uses the initial
orientation decision, which leaves a direct STL in its imported orientation
unless another transform changes it.

## OrcaSlicer behavior

References are to v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
`src/libslic3r/PrintConfig.cpp:12946–12949` declares `ensure_on_bed` as a scalar bool
with default false. The CLI accepts bare true and normalizes attached
boolean values, including `=0`. The final occurrence supplies the scalar.
See `src/libslic3r/Config.cpp:1758–1781,1865–1872,1900–1906`.

The transform loop defers the lift regardless of where the flag appears in
argv. After the loop, orientation and arrangement run before the flag is
read and `ModelObject::ensure_on_bed()` is called. Its default argument is
`allow_negative_z=false`. It checks `auto_drop` and offsets the instances
by the negative first-instance minimum Z. The lift changes instance Z
and preserves XY, mesh coordinates, and volume transforms. See
`src/OrcaSlicer.cpp:5067–5068,5267–5286,6272–6281`,
`src/libslic3r/Model.hpp:519`, and `src/libslic3r/Model.cpp:1632–1672,1896–1927`.

`orient` is an integer with default 0. Values 0 and 1 set the orientation
requirement, while value 2 retains the initial requirement. The fresh STL
load leaves that requirement unset, so the later orientation loop skips
it. See `src/libslic3r/PrintConfig.cpp:12972–12976` and
`src/OrcaSlicer.cpp:1969–1978,4973–5003,5267–5286`.

## Ares integration

Admit the flag in `crates/ares-cli/src/args.rs` for the direct STL route and
use the scalar boolean parsing in `crates/ares-cli/src/args/booleans.rs`.
Pass the resolved value from `crates/ares-cli/src/direct_stl.rs` to the
core slice path. Apply the lift to the loaded project before plate
processing, after orientation and any packing. Both the direct profile
slice and the arranged STL precheck pass through
`crates/ares-core/src/project_slice/profile_entry.rs::load_profile_slice`.
Reuse `Project::ensure_import_objects_on_bed` in
`crates/ares-core/src/project/domain/placement.rs` for the fresh STL's
single auto-drop instance.

Admit `--orient 2` for this route in
`crates/ares-cli/src/direct_stl/orient.rs`. The existing dispatch in
`crates/ares-cli/src/direct_stl.rs` already forces orientation only for
`--orient 1`, so value 2 follows the omission path.

## Saved-project slice route

The same flag applies to a saved 3MF sliced with `--slice <n>` and
`--outputdir` on the direct CLI route, under the same admission as
the saved volume transforms (single `.3mf` input, no preset
replacement, no `--uptodate` refresh, no settings/model export).
Upstream reads the flag only after transforms, orientation, and
arranging (`src/OrcaSlicer.cpp:5067–5069,6272–6281`), over every
loaded model object, so its argv position does not matter and
`--ensure-on-bed=0` is an admitted no-op. `ModelObject::ensure_on_bed`
returns early unless the object drops automatically
(`src/libslic3r/Model.cpp:1896–1921`); Ares reads that state from
the real per-instance `auto_drop` parsed from the saved item
(`@auto_drop`, default true) through the existing
`ensure_import_objects_on_bed` predicate — no constant substitute.
No measured witness reaches `auto_drop=false` on this route, so the
lift is witnessed on auto-drop objects only and the predicate is
kept as the upstream early return.

Thread the resolved boolean through `SlicerContext`
(`cli_ensure_on_bed`, mirroring `cli_force_arrange`) into the
`SavedCliBytes` carrier at the constructions that already carry
saved transforms, and apply `ensure_import_objects_on_bed`
after transforms, orientation, and forced arrange in the slice
prepare step. Carriers without a transforms channel (forced
refresh streaming, validated catalog) keep the flag unset, exactly
as they keep transforms unset. The preset-replacement route and
plain (non-saved) 3MF inputs have no such carrier and keep the
current refusal; they are deferred with their baseline gaps.

Parity witness: a 10x30x10 bar STL resaved by Native at test
runtime (`--export-3mf` with the repository preset fixtures), then
sliced `--slice 1` with and without `--rotate-x 90`:

| Arguments | Expected result |
| --- | --- |
| `--rotate-x 90` | Sunk rotated pose; the control |
| `--rotate-x 90 --ensure-on-bed` | Lifted pose, whole output differs from the control |
| `--rotate-x 90 --ensure-on-bed=0` | Whole output matches the control |
| `--ensure-on-bed` | The grounded saved pose, matches the omitted-flag control |

## Prior saved-project implementation

The unmerged saved-3MF patch `7c649bb5ea` establishes two rules reused
here. It resolves the final boolean value and invokes first-instance
minimum-Z grounding after arrangement. Ares already has the scalar bool
parser and the auto-drop grounding operation, so this slice wires those
operations into the direct STL route. The current saved-plate rotation
implementation `8d7fd8d6a5` supersedes the patch's X/Y rotation code, and
`42adba8aaf` applies that same rotation math to a direct STL. The patch's
saved-3MF grounding contract is landed by the saved-project slice
route above, threaded through the same carrier as the saved
transforms and applied with the same auto-drop grounding operation.

## Parity cases

Use a closed asymmetric STL on a centered bed with explicit presets,
`--arrange 0`, and `no_brim`. Compare exit status, output inventory,
complete normalized G-code, and the normalized `result.json` under both
reference profiles.

| Arguments | Expected result |
| --- | --- |
| `--rotate-x 90` | Rotation succeeds with 16 printed layers |
| `--rotate-x 90 --ensure-on-bed` | Explicit lift succeeds with 34 printed layers |
| `--rotate-x 90 --ensure-on-bed=0` | Whole output matches the rotation-only control |
| Omitted orientation | The imported orientation is preserved |
| `--orient 2` | Whole output matches omitted orientation |
| `--orient 1` | The existing forced-orientation path produces 30 printed layers |
