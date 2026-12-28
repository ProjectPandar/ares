# CLI preset sliced export arrangement on saved BBL projects

Upstream authority: OrcaSlicer v2.5.0-beta `345efec64c7b95a05ce5cf96df0dde66a158835c`.

`OrcaSlicer.cpp:5687,6016-6034` selects the global saved-project arranger for
`--slice 0` (`plate_to_slice == 0`), while `--slice N` uses the per-plate path.
The batch 9b replacement path already carries `selected` into
`ProjectSource.plate`. In `project_slice/profile_entry/load_helpers.rs`,
`plain_arranger` is restricted to non-BBL inputs (`plain_cli_input &&
!bbl_family`), with the plain arrange gate reduced to
`!matches!(replacement_arrange, Some(CliArrangeMode::Disable))`; a BBL
`ReplacementCliBytes` saved project with no selected plate uses
`arrange_cli_saved_project` and hands over `allow_rotations`,
`allow_multicolor_oneplate`, and `align_to_y_axis`. The non-BBL branch in
`state/placement.rs` already gates on the family.
