# Plain 3MF placement before the print volume check

## Placement

OrcaSlicer 2.5.0 loads a plain 3MF with arrangement enabled and grounds
its objects. A positive plate selector resets to zero for this input
(`OrcaSlicer.cpp:1545,1768,1926,1978,2042–2046`). The `--arrange` option
can disable or force arrangement. Other values preserve the load decision
(`:5051–5066`).

The direct CLI must retain this decision even when no presets are supplied.
Use the same plain project placement as for [loaded settings](cli-plain-3mf-slice-placement.md).
Apply it before creating the views for slicing. Preserve the loaded pose
with `--arrange 0`. Saved Bambu projects keep their existing load decision.

## Reporting

The packer records whether it ran without rotations
(`OrcaSlicer.cpp:5269,5619,5964,6011–6013`). Carry that result through plate
preparation, including when slicing all plates with loaded settings.

On each plate, `Model::update_print_volume_state` counts the instances fully
inside the print volume (`Model.cpp:839–852,2548–2562`). A count of zero
stops slicing before apply with code `-50`. When arrangement ran without
rotations, the reason includes the `--allow-rotations` hint. The CLI also
writes the reason with the plate number to stderr. With rotation enabled
or arrangement disabled, the report uses the generic empty plate reason
and stderr stays empty (`OrcaSlicer.cpp:6558–6573`). The later empty print
check at `:7050` keeps the generic reason.

## Verification

Compare the public CLI with live OrcaSlicer on generated plain 3MFs.
Check the exit status, stderr, report and output inventory.

- A 120 mm tower exceeds the default 100 mm height. Check the hint for
  automatic and forced arrangement on `--slice 0` and for `--slice 1`.
  Check the generic reason with `--allow-rotations` and `--arrange 0`.
- A taller tower exceeds the loaded printer's height. Check the same
  distinction when slicing all plates with external presets.
- A 10 mm cube at X = 300 lies outside the default bed. Arrangement moves
  it inside so that validation reaches the default printer's missing
  extrusion reset (`-51`). Disabling arrangement leaves it outside (`-50`).
