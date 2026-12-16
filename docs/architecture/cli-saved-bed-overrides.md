# Place a saved CLI project after a bed override

This slice ports saved plate placement from OrcaSlicer v2.5.0
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. References below use
`OrcaSlicer/src`. The inputs are current BBL-family 3MF projects sliced
through the direct CLI with embedded presets, a rectangular bed and no
active wipe tower. Selector 0 loads all plates. A positive selector
limits the imported objects while retaining the original plate slots.

## Read the bed twice

`OrcaSlicer.cpp:187–191,1758–1768,1899–1916` reads the saved printable
area, height, legacy exclusion points and clearance values before the
preset merge. The CLI applies print overrides after the loaded presets
and completes the effective print config at lines 4158–4168 and
4248–4259. The direct bed keys are `printable_area`, `printable_height`
and `bed_exclude_area` (`libslic3r/PrintConfig.cpp:1021,1054,1142`).

Use the XY bounding box over **all** printable points. Truncate its
extents and the height to integers. The saved XY extents start at zero
when a stored area has fewer than four points. An absent area is first
created with the 200 × 200 default at `libslic3r/PrintConfig.cpp:1021–1025`
(`option(..., true)` at line 1899). An absent height starts at zero.
Replace each zero old dimension with its current
value. Only a BBL-family project with three positive resulting old
dimensions enters the comparison (`OrcaSlicer.cpp:4350–4382,4414–4443`).

Choose once, in order, for both placement and the selected sequential
clearance check at lines 5329–5341.

1. A decrease in **any** dimension selects `shrink_to_new_bed = 2` and
   emits the reduced-size error log at line 4420. Continue slicing.
2. Otherwise, wider or deeper selects `1`. This takes precedence over a
   simultaneous change to the exclusion list.
3. Otherwise a nonempty current exclusion list unequal to the saved
   ordered points selects `2` without the reduced-size diagnostic.
4. Otherwise keep the pose. A height increase alone and an origin shift
   alone preserve the pose. Only this unchanged case allows the separate
   clearance-driven arrangement of a selected plate.

## Translate before packing

`OrcaSlicer.cpp:4445–4456,4539–4597,4619–4713` loads the old grid with
current shapes. For growth, add half the change of each integer XY
extent. For branch 2, center the loaded object bounds in the new frame.
On each axis with extent `D` the target is `(D + E) / 2`. The exclusion
span `E` is point 2 minus point 0 when at least four points exist, zero
otherwise. Use `D / 2` if `E > 0` and the bounds exceed `D − E`. An
offset printable polygon contributes its dimensions to the calculation.
The grid origin of the first plate stays at zero.

Apply the offset in XY to the instances and the stored first tower
anchor, even for a disabled tower. Preserve Z. The resulting plate uses
the effective dimensions (`slic3r/GUI/PartPlate.cpp:4763–4779,6423–6442`).
The later `--arrange` action at `OrcaSlicer.cpp:5051–5066,5343–5347,5619`
can still force packing. Disabling packing leaves the translation intact.

## Rust boundary and checks

In `crates/ares-core/src/project_slice/state.rs` and `state/placement.rs`,
capture the loaded direct CLI project before `ProjectInput::load` and
compare the effective settings after validation. Move it before the
downward check, transforms and arrangement. Extend the existing
`project/domain/profile_input/recenter.rs` placement operations. Keep
`profiles/project_refresh.rs` and explicit profile composition on their
existing paths. Send the two integer sizes to the CLI adapter during
load so `crates/ares-cli/src/diagnostics.rs` can write the line through
`DiagnosticLog::error` in order, respecting `--debug` and `--logfile`.

Resave the tracked X1C and MK4 stock projects with each live Native
reference. Verify the X1C 27 × 42 exclusion shifts XY by (13.5, 21) mm
and the MK4 375 × 315 growth by (62.5, 52.5) mm. Include reductions,
combined overrides, origin shifts, unchanged dimensions and the log
controls. Compare full ordered plate G-code after the generator banner,
reports apart from elapsed times, exit status, streams and log bytes.

## Retain the saved grid

`libslic3r/Format/bbs_3mf.cpp:2202–2221,2432–2499` selects objects by
plate membership on import. `OrcaSlicer.cpp:4445–4456,4525–4597,4628–4696`
measures all loaded plate bounds before moving any instance. An empty
slot has a zero box. For zero-based column and row indices, the origin
is `(column × 1.2W, −row × 1.2D)` using the integer dimensions of that
grid (`slic3r/GUI/PartPlate.cpp:6010–6032,7041–7054`).

* For growth, add the change in plate origin to the half-size delta.
  Each local tower anchor receives only the plate-zero shift. Growing
  a 220 mm square to 330 mm moves the second plate origin from X 264
  to 396 mm. Its model shifts by (187, 55) and its anchor by (55, 55).
* For reduction or changed exclusion, subtract each old world bounds
  center from the target plus the new origin. The anchor takes this
  shift plus the old origin minus the new origin. Apply each shift to
  its original slot, including the unloaded ones.
* `libslic3r/Config.hpp:451–459,676–679` reads a missing tower entry
  from the current first entry and extends the vector on write. The
  first entry has already moved by the time the second one is read.

In `project_slice/state.rs`, pass the selection to `BedChange::apply`
in `project/domain/profile_input/recenter/direct.rs`. Use the existing
`prepare_import_scope` before measuring the reduction or exclusion
bounds. Reuse `recenter_shrunk_bed` and `translate_to_larger_bed` for
world and local shifts. Retain the existing final plate selection,
forced arrangement and reduced-size diagnostic order.

Resave `tests/parity/custom-gcode-overview/two-plates.3mf` with Native.
For the 27 × 42 exclusion, check tower X values `28.5,42` on selector 0,
`28.5,416` on selector 1 and `138.5,152` on selector 2 through the full
G-code comparisons. Cover combined overrides, height, origin changes,
forced and disabled packing, and plate filenames after selection.

Shared-extruder centers, legacy grid migration, active tower estimation,
general polygon placement, stale plate membership, export-only actions
and altered refresh behavior are outside this slice.
