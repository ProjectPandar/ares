# Saved sliced print sequence resolution

OrcaSlicer v2.5.0 resolves the project-preset refresh before it builds the
sliced plate metadata. For a BBL saved project, `OrcaSlicer.cpp:2778-2779`
enables the refresh when `--uptodate` is set or any
`different_settings_to_system` column is non-empty. `OrcaSlicer.cpp:3167` and
`:3196-3200` then load the printer and print presets through
`Preset::load_external_config` (`libslic3r/Preset.cpp:1090-1125`). That
function applies the project values over the system default and, when the
different-keys list is non-empty, `PrintConfig.cpp:12186-12198` replaces every
key that differs from the base preset and is not in the list. A printer-only
override therefore reverts an unlisted global `print_sequence` to the system
preset's by-layer value.

The plate archive is written after slicing. `OrcaSlicer.cpp:7977-7995` reads
`PartPlate::get_print_seq()` (`slic3r/GUI/PartPlate.cpp:359-384`): a plate's
own `print_sequence` wins, otherwise the refreshed global `m_print_config`
value decides. `PlateBBoxData::to_json`
(`libslic3r/GCode/ThumbnailData.cpp:28-44`) serializes the resulting
`is_seq_print`, and `libslic3r/Format/bbs_3mf.cpp:6654-6668,7045-7062` writes
it to `Metadata/plate_N.json`.

The Rust sliced archive already carries the post-refresh effective settings
in `SlicedArchive.project_settings` (`project_slice/gcode_emit/archive.rs`).
`project/export/xml/plate.rs` is the destination for `is_seq_print`; it
resolves the flag from that raw `print_sequence` and the plate's own saved
sequence, matching the upstream order. The separate flag on
`project/export/package.rs::EffectivePlate` is removed; the plate's own wire
`print_sequence` remains for `xml/plates.rs`.

Included: saved sliced 3MF exports on the single-plate CLI and selection
paths, where the plate record supplies a plate setting. `--uptodate` and any
non-empty `different_settings_to_system` column that triggers the refresh are
covered.

Deferred: unsliced and arranged exports that pass no plate setting (they keep
`is_seq_print=false`), direct STL sliced exports without a saved plate record,
minimum-save skip-model exports, and any change to slicing, placement,
travel, tool ordering, or the estimator.

Tests use Native-resaved tracked projects: a rod-only override on a by-object
project, `--uptodate` on the unchanged project, and a by-layer printer
override control. Each compares the full sliced archive through the existing
member comparator.
