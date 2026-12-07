# The printable-size admission belongs to the supplied-configs refresh

Upstream: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

A project whose embedded printable size exceeds its system printer preset's is refused by `--uptodate` here and
sliced by upstream. The check upstream runs belongs to a narrower path than the one it is wired to.

## Upstream owner

The admission lives inside the supplied-configs branch, not the refresh as a whole:

1. `OrcaSlicer.cpp:2539` enters on `is_bbl_3mf && up_config_to_date`, and `:2540` requires
   `uptodate_configs.size() > 0` — the files named by `--uptodate-settings`.
2. Each such file is read into `config` by `load_config_file(file, config, config_type, config_name, ...)`
   (`:2545`), and the check sits in the `config_type == "machine"` branch at `:2563-2600`.
3. It compares the embedded size, read from the project at `:1899-1909` into `old_printable_width/depth/height`,
   against `orig_printable_width/depth/height`, read from `config` at `:2579-2588`. Because of step 2 those
   values are the **supplied machine file's**, so the comparison asks whether the project outgrows the machine
   the caller just named.
4. On `old_* > orig_*` in any axis, `:2593-2598` records `CLI_MODIFIED_PARAMS_TO_PRINTER` and exits.

The bare `--uptodate` refresh is a separate and later path: `:2776-2782` sets `refresh_unlisted`, and the copy
loop at `:3187-3193` applies the stored presets' system values. No printable-size check exists on it, so a
project whose embedded bed is larger than its system preset's is admitted and sliced.

## Ares boundary

`crates/ares-core/src/profiles/project_refresh.rs:344-347` runs the check for every
`ProjectPresetPolicy::Cli { uptodate: true }`, with no regard for whether any machine config was supplied.

`reject_oversized_machine` (`:363-388`) then takes the comparison target from the **system** preset catalog
(`:373`, `lookup().system(ProfileKind::Machine, name, slot)`) and compares the embedded size against it
(`:376-379`), raising `SliceError::PrintableSizeExceedsDefault` (`crates/ares-core/src/slice_error.rs:67,206`;
rendered at `crates/ares-cli/src/failure.rs:151`).

Two things therefore have to change together: the gate, and the value compared against. The policy currently
carries only `uptodate: bool` (`:109`, `:194-197`), while the argument that should select the path already exists
at `crates/ares-cli/src/args.rs:116,227`.

## Included behavior

1. Bare `--uptodate`, with no `--uptodate-settings`, never runs the printable-size admission. The project is
   refreshed and sliced.
2. With `--uptodate-settings` naming a machine config, the admission runs as it does today, and the size it
   compares against is that supplied config's rather than the system preset's.
3. The message text and the exit code for the supplied-file rejection are unchanged.

## Deferred behavior

**Placement.** Upstream's `--uptodate` route also moves a single-plate project when the refreshed bed differs:
the selector at `:4414-4443` sets `shrink_to_new_bed = 2` when any embedded dimension exceeds the refreshed one
(`:4418`, `:4424`), and the placement runs at `:4539-4713`. On the witness fixture below the reference's object
centre sits at X 127.5 on the refreshed 255 mm bed, where the embedded 340 mm bed would put it at X 170. That
placement is specified separately, as "Recenter a refreshed CLI plate when its bed exclusion changes", and is not
ported here. Until it lands, this slice brings the project's **admission** into line, not its bytes, and the
witness asserts only the former.

**The plater route.** Upstream's GUI has no equivalent move. `shrink_to_new_bed` occurs only in
`OrcaSlicer.cpp`; `Plater::priv::set_bed_shape` (`src/slic3r/GUI/Plater.cpp:14995`) reshapes the bed without
touching instances; and the one instance translation on a size change (`:10174-10188`) is gated on a project file
older than 1.5.9 (`:9407-9411`) and skips the first plate. A plater-side slice of a refreshed bed is therefore
not implied by this one.

## Verification

**Witness.** Bare `--uptodate --slice 1` on `tests/parity/template-rng/raise3d-dual.3mf` — embedded
340 x 300 x 300, system preset "Raise3D Pro3 0.4 nozzle (Dual)" 255 x 300 x 300 — is admitted and exits as the
reference does, where today it fails with the printable-size error and writes no G-code.

That fixture's start G-code draws from the template RNG, so its prime-line coordinates differ per seed and a
bare byte comparison is not stable. The case belongs beside the existing seeded cases in
`crates/ares-cli/tests/orca_parity/runner/template_rng.rs`, which gate on `seeded_reference_enabled()` and pin
`ORCA_REPLAY_SEED` (`seeded_template_raise3d_dual`, helper `verify` at `:120`).

**Controls.** The two cases in `crates/ares-cli/tests/orca_parity/cli_uptodate_printable_size.rs` keep
their present outcomes, including the rejection for a supplied machine smaller than the embedded size, which is
the path this slice preserves. `--slice 1` without `--uptodate` on the same fixture keeps matching the reference.

**Reach.** Among the projects under `tests/parity`, only the three `template-rng` Raise3D fixtures carry an
embedded bed larger than their system preset's, so they are the only ones that reach this check on the bare path.
