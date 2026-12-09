# Direct-STL CLI arrangement and print-volume admission

Status: specification only. Ares baseline: `5b5c653bc0a45e8adbfc048dfde2f38949e0c5bb`.
Native oracle: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Witness and upstream boundary

With `--slice 1`, a 20 mm STL cube at XY `[-10,10]`, Z `[0,20]` fails on
five stock presets in both Official and Seeded Native lanes: Anycubic Kobra 3
with 0.2, 0.4, 0.6 and 0.8 mm nozzles, and Construct 1 with a 0.4 mm nozzle.
Native returns shell exit `206`, writes `result.json` with `return_code: -50`
and `plate_index: 1`, and writes no G-code. Ares centers the cube, returns
`0/0`, and writes G-code. Explicit `--arrange 1` reproduces the same mismatch
on the Kobra 3 0.2 and Construct 1 witnesses.

Native runs **global arrangement** for this input. `OrcaSlicer.cpp:2042–2045`
resets a positive plate selection before arrangement for non-BBL input. The
instance enters the global candidate set at `:5688–5716`; the selected-plate
membership branch at `:5814–5845` is not involved. `:5963–6013` prepares the
arrange parameters, runs `arrangement::arrange`, and records whether it ran
without rotations. The slice action re-reads the requested plate at
`:6441–6445`. The printed `--slice` value is not an arrangement filter.

In the pinned `libslic3r` implementation, `Arrange.cpp:1328–1334` copies the
packer's translation, rotation and bin ID into the candidate. `Arrange.hpp:47`
defines `UNARRANGED = -1`. `slic3r/GUI/PartPlate.cpp:7825–7834,7923–7931`
leaves such an instance at its input pose. Physical containment is a separate
step: `Model.cpp:839–852` updates instance state using the actual build
volume, and `OrcaSlicer.cpp:6558–6573` rejects a zero count before `Print::apply`
(`:6986`). An unarranged instance can still be fully inside the physical bed.

## Existing arranger is sufficient for the placement witnesses

Both Native and the existing Ares CLI arranger select the object and return
`UNARRANGED` with zero XY translation for **both** input poses on each machine.
A read-only probe linked the unmodified baseline `ares-core` and called the
public `slice_stl_models_with_load_settings` with one STL, the same loaded
preset files, `Placement::Arrange`, and plate selection `1`. It measured
`bed_idx`, translation and rotation after the call to `arrange` in
`crates/ares-core/src/plater/arrange_job.rs:226–227`. The public
`export_imported_stl_3mf` ran the same CLI arranger and independently confirmed
unchanged exported model geometry and transforms versus `Placement::None`.

| Stock witness | Input XY center (mm) | Native bed index | Ares bed index / XY translation / rotation | Ares `Arrange` versus `None` |
|---|---:|---:|---|---|
| Kobra 3 0.2 (0024) | `(0,0)` | `-1` | `-1` / `(0,0)` / `0` | Both fail pre-apply volume admission |
| Kobra 3 0.2 (0024) | `(127.5,127.5)` | `-1` | `-1` / `(0,0)` / `0` | Byte-identical G-code |
| Construct 1 0.4 (0134) | `(0,0)` | `-1` | `-1` / `(0,0)` / `0` | Both fail pre-apply volume admission |
| Construct 1 0.4 (0134) | `(112.5,130)` | `-1` | `-1` / `(0,0)` / `0` | Byte-identical G-code |

Kobra's 1 mm shrink leaves a `253 × 253` mm arrange bed with two fixed
exclusions. Native traces contain 32 virtual exclusion items (two per bin on
16 bins); Ares has 72 (two per bin on 36 bins). This difference does not change
the four observed packer results. The built-in trace does not identify the
internal Kobra fit check that returned `UNARRANGED`. Construct has no fixed
exclusion items in either run. Its 122 mm skirt margin produces a `19 × 16` mm
arrange rectangle, too small for the cube, without shrinking its physical
build volume. The relevant margin and shrink owners are `Arrange.cpp:150–158,
195–219,354–365`, already represented in `arrangement/params.rs`. Do not change
the packer, the exclusion count, or bed geometry in this slice. The G-code
identity in the table is within Ares, not a claim of complete Native/Ares
G-code parity on these printers.

## Required behavior and Rust destination

1. For **one direct STL sliced with loaded machine/process/filament settings**,
   omitted `--arrange` and explicit `--arrange 1` must run the existing CLI
   global arrangement before selecting the output plate. Replace the
   `Placement::Center` choice for this route, which currently comes from
   `crates/ares-cli/src/direct_stl/arrange.rs` and is used in `direct_stl.rs`.
   Reuse `project_slice/cli_stl.rs` and `plater/arrange_job/cli.rs::arrange_cli_stl`
   in `ares-core` for the arranged model path. Do not use the requested plate
   number to choose the arrangement scope or change existing all-plates
   enumeration. `--arrange 0` keeps the input pose without arranging.
2. Keep the CLI arranger's existing pose handling for `UNARRANGED`, then let
   `ares-core/src/project_slice/state.rs::apply_plate` use the physical
   `BuildVolume` port in `state/print_volume.rs`. A placed item uses its
   arranged pose. An unarranged item uses its original pose. Neither lack of
   placement nor an out-of-bed **input** pose is by itself a slice failure.
3. Carry whether the CLI actually ran arrangement with rotations disabled to
   the **pre-apply** zero-count branch, and report it through
   `ares-cli/src/direct_stl/plates.rs` and `failure/mapping.rs`. Do not infer
   it from flag presence, a failed placement, or a generic `NoSuitableObjects`
   error. For that branch, preserve `206/-50` and `plate_index: 1` for these
   witnesses. Match Native's `error_string` below and emit the same reason to
   stderr prefixed `plate 1: ` and followed by a newline. Emit no G-code.

   > No object is fully inside the print volume. Arrange ran without rotations. If an object only fits the bed when rotated, pass --allow-rotations. Otherwise the plate is empty or an object is larger than the printable area or height.

   Skipped arrangement and the later `Print::empty()` check retain their
   existing diagnostics. Do not change [applied `Print::validate`, loaded-config
   validation, or the embedded 3MF `post_process` gate](direct-stl-print-validation.md).
4. Defer `--allow-rotations` argv support. Native recognizes the flag and the
   raw witnesses then fail with the generic `206/-50` reason; current Ares
   rejects the argument with exit `2`. Do not add the flag or simulate its
   behavior here. Project/3MF, multiple inputs, CAD, export-only,
   options-only/defaults, profile APIs, and GUI/WASM routes remain unchanged.

## Public CLI acceptance

- In both Native lanes, compare all five stock raw witnesses for `--slice 1`
  with default arrangement. For 0024 and 0134 compare forced arrangement as
  well. Check exit, `return_code`, `plate_index`, exact reason and stderr, and
  result-only output. Confirm that the baseline admitted the raw witnesses.
- Keep centered omitted and `--arrange 0` successes for both focused presets.
  Also check centered `--arrange 1`. Compare Ares G-code to its centered
  no-arrange output to catch relocation, not only a failed slice. The centered
  fixtures differ from the raw fixtures only by the XY translation in the table.
- Keep the successful inherited Snapmaker U1 `--arrange 1 --slice 0` control
  and its Native G-code comparison (excluding the generator line). Test a
  successful placement on this eligible route using a position that would
  fail volume admission without movement, so an implementation that always
  keeps the original pose cannot pass. Keep `--slice 0` output enumeration
  independent of arrangement. The Native `--slice 0` traces for the two
  focused machines are corroboration, not a separate implementation target.
- Use the same presets and STL bytes for both engines, preserve per-run
  outputs, and report any lane disagreement. If an additional stock case
  needs a packer or geometry change, stop and identify the exact upstream
  owner before expanding scope.
