# SPEC: Allow rotations in direct STL arrangement

Upstream: OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Prerequisite: the [direct STL arrangement route](direct-stl-cli-arrangement.md)
at `22b159e7d0ac60e5d6b4d1f531a040daa876d6d3`. That route already arranges a
single STL with loaded settings but does not accept `--allow-rotations`.

## Native contract

| Source | Behavior to preserve |
| --- | --- |
| `libslic3r/PrintConfig.cpp:13202–13205` | `allow_rotations` is a CLI boolean and defaults to false. |
| `libslic3r/Config.cpp:1758–1780,1811–1820,1847–1855,1900–1906` | Bare `--allow-rotations` sets true without consuming the next positional token. The `--allow-rotations=VALUE` form uses Native's case-insensitive boolean normalization, including `1`/`0`, `true`/`false`, `yes`/`no`, `on`/`off`, and `enabled`/`disabled`. |
| `OrcaSlicer.cpp:1597–1599,5963–5965` | Read the boolean from CLI config and pass it to `arrange_cfg.allow_rotations` in global arrangement. It does not enable arrangement by itself. |
| `libslic3r/Arrange.cpp:395–399,1175–1189` | True selects the four candidate angles `0`, `π/4`, `π/2`, and `3π/4`, plus the minimum-area bounding-box starting rotation and the box-fit adjustment when applicable. False selects only zero and skips the starting rotation. |
| `OrcaSlicer.cpp:6009–6013,6558–6573` | The pre-apply zero-object diagnostic adds the no-rotation advice only if arrangement actually ran with rotation disabled. Running with rotations enabled does not promise a fit. |

## Rust destination and scope

Add the `--allow-rotations` CLI argument to
`crates/ares-cli/src/direct_stl/arrange.rs::DirectArrangeArgs`, flattened by
`DirectSliceArgs` in `crates/ares-cli/src/args.rs:174–175`. Thread its value
along the existing loaded-settings direct STL slice path to
`crates/ares-core/src/plater/arrange_job/cli.rs::arrange_cli_stl` on the
single-STL branch of `project_slice/profile_entry.rs`. Set the existing
`ArrangeSettings::enable_rotation`; `plater/arrange_job/params.rs:41` already
projects it to `ArrangeParams::allow_rotations`. The pre-rotation and angle
selection are already ported in `arrangement/arrange.rs:123–126,153–162`.
Replace the CLI route's fixed rotation default with the parsed value. Do not
add a packer, pre-rotate the input outside arrangement, or change the GUI
arrangement defaults.

The value applies only when this route actually arranges. Omission retains the
existing default, `--arrange 1` still runs the existing global route, and
`--arrange 0` leaves the input pose alone even with the flag set. Keep reporting
whether the executed arrangement disabled rotations, not whether the flag was
spelled or whether the packer found a placement.

Included: direct slicing of one STL with loaded machine, process, and filament
settings through the existing global arrangement route. Deferred: saved 3MF
and selected-plate arrangement, multiple positional inputs, CAD or assembly,
export-only actions, options-only/defaults, profile APIs, and GUI/WASM routes.
The slice does not change bed or exclusion geometry, arrangement eligibility,
plate selection, or other transforms.

## Public verification

Use a deterministic, synthetic asymmetric prism and a rectangular build area
where Native chooses a visibly different in-plane pose with rotations enabled.
For example, use a long notch on one side to distinguish rotation from simple
recentering, and leave room for both the omitted and enabled cases to slice. On
Native, confirm the orientation of identifiable asymmetric segments in the
emitted toolpath changes, not merely the position of the bounding box. If the
geometry does not cause a rotation, it is not the positive witness.

Use the same STL and presets for these public CLI cases:

| Options | Observable result to compare |
| --- | --- |
| `--allow-rotations` | Native rotates the object relative to the omitted control. On the base, Ares rejects the argument; after the port it must match Native. |
| Omitted | Default arrangement retains the no-rotation behavior. |
| `--allow-rotations=0` | Same result as the omitted control, with explicit false syntax. |
| `--arrange 0 --allow-rotations` | A known-valid input pose is unchanged. Compare to `--arrange 0` without the flag to distinguish routing from an unconditional transform. |

In official and seeded lanes, compare exit status and result code, then the
**entire ordered G-code byte stream** on success using the existing strict
comparator and its existing producer and vendor timestamp normalization only.
Geometry observations explain the witness; they do not replace full-stream
comparison. Do not commit Native output.

If an existing direct-STL out-of-bed case stays out of bed with rotation on,
reuse it as a small diagnostic control: compare exit `206`, `return_code: -50`,
plate index, exact report reason and stderr, and absence of G-code. The enabled
case uses the generic reason. A case that ran with rotation disabled uses the
existing no-rotation advice. Do not change other rejection paths.
