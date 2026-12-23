# Precise Seam warnings

## Upstream source boundary

Pinned upstream: OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

| Upstream file & symbol | Responsibility |
| --- | --- |
| `src/libslic3r/GCode/PreciseSeam.hpp:45-87` | `failed_fragment_log_limit = 10`, `PreciseSeamWarnings` masks (`multiple_intersections`, `full_containment`, `failed_types`), fragment counters, per-modifier `ModifierUsage` (`checked`, `reached`, `fully_blocked`), menu-order `type_bit`. |
| `src/libslic3r/GCode/PreciseSeam.cpp:321-365` | Fragment binding outcomes: normal bind, rare-case snap/contact recovery (`[PreciseSeamFragmentRecovered]` log, no user warning), discarded fragments (`[PreciseSeamIntersectionFailed]` log; Ares keeps `discarded_fragments` for the type mask and `reached`, not the log counter). |
| `src/libslic3r/GCode/PreciseSeam.cpp:676-692` | `record_extraction`: mark `failed_types` when `discarded_fragments > 0`; mark modifier `checked`; mark `reached` for segments, full containment, or a discarded fragment. |
| `src/libslic3r/GCode/PreciseSeam.cpp:695-752` | Strong insertion records extraction, marks `full_containment` and skips that modifier, marks `multiple_intersections` when more than one segment exists, and selects the longest/tie rear-left segment. |
| `src/libslic3r/GCode/PreciseSeam.cpp:929-1036` | Weak collection records extraction; full containment becomes a whole-perimeter zone; `apply_weak_modifiers_to_perimeter` marks `fully_blocked` for the last whole-perimeter Blocked zone when every candidate stays Blocked. |
| `src/libslic3r/GCode/SeamPlacer.cpp:2115-2147` | `SeamPlacer::init` clears `m_precise_seam_warning`, shares one `PreciseSeamWarnings` across all print objects, and registers every strong/weak modifier (`modifier_usage.try_emplace`). |
| `src/libslic3r/GCode/SeamPlacer.cpp:2215-2318` | Builds one combined warning per print: parts in order failed types, multiple intersections, full containment, fully blocked modifiers, no-effect modifiers; type masks list menu names (`Seam Center`, `Seam Left`, `Seam Right`, `Seam Enforced`, `Seam Blocked`, `Seam Neutral`) once each; fully-blocked/no-effect name the first modifier in print and volume order and append `(<n> in total)` when more than one; prefix `Precise Seam: `, separator `; `, suffix `. Seam placement may differ from expected.` |
| `src/libslic3r/GCode.cpp:4496-4503` | During G-code export, `m_seam_placer.init` prepares the text and `print.active_step_add_warning(NON_CRITICAL, text, SlicingPreciseSeamWarning)` raises it inside the export step (`PrintStep::psGCodeExport = 2`). |
| `src/libslic3r/PrintBase.hpp:66-75,443-481` | `SlicingPreciseSeamWarning = 6`; `SlicingStatus` carries warning step/type/level/text. |
| `src/OrcaSlicer.cpp:312-336,456-473,505-575,7142-7178` | Warning statuses queue in `g_slicing_warnings` and publish to the progress pipe as `"warning"` JSON records; the pre-export check consumes queued statuses for the current plate (`warning_message`, `slicing_warning_non_critical`, `--strict` rejection). A warning raised during export is not consumed by that plate; on a following plate it is consumed before that plate's export. |

## Native behavior proven with live runs

- Single plate (`noeffect.3mf` / `fullcontain.3mf`, `--slice 1 --outputdir out`):
  `rc=0`, `result.json` has `sliced_plates[0].warning_message == ""` and
  `warnings == []`. With `--strict`, `rc=0` and the same report.
  `--pipe` emits the warning record after the `Generating G-code` record at
  `plate_percent=80`, `total_percent=75` (for example
  `Precise Seam: a perimeter is fully inside a modifier, the modifier was not applied to it (Seam Center). Seam placement may differ from expected.`).
- Two plates (`two-plate-warning.3mf`, plate 1 has a full-containment Seam
  Center modifier, plate 2 has no modifier, `--slice 0 --outputdir out`):
  `rc=0`; plate 1 `warning_message == ""`; plate 2
  `warning_message` contains the combined Precise Seam text and `warnings`
  contains one `slicing_warning_non_critical` entry with `plate_id: 2` and
  the same text. With `--strict`, `rc=156` (`CLI_SLICING_ERROR`), plate 1's
  G-code is kept, plate 2's G-code is not written, plate 2's report has
  `triangle_count: 0`, the warning text, and the `warnings` entry. The pipe
  warning record is emitted during plate 1 (`plate_index=1`,
  `plate_percent=80`, `total_percent=39`).
- Spiral mode (`spiral_mode=1`) on the same three fixtures still warns in
  Native: `--slice 1 --pipe` emits the same single-plate warning records and
  empty result.json warning fields, and `--slice 0 --pipe` carries the warning
  to plate 2's `warning_message` and `warnings`; G-code remains the spiral
  output.
- Therefore the single-plate result.json/strict behavior is not a claim for
  multi-plate runs: the export-step warning stays queued and is consumed at
  the next plate's pre-export check.

## Ares destination boundary

- `crates/ares-core/src/project_slice/seam_placement/precise_seam/warnings.rs`:
  `PreciseSeamWarnings` (atomics + immutable `BTreeMap<ModifierKey, ModifierUsage>`),
  extraction recording, type masks, and exact combined text assembly.
  `ModifierKey` is `(source_object_index, volume_index)` so shared model
  objects across instances deduplicate while separate objects/modifiers remain
  distinct.
- `seam_placement/precise_seam_warnings.rs`: registers all precise-seam
  volumes of the plate's print objects before the parallel phase, builds the
  print-order modifier list for first-modifier naming, and evaluates modifiers
  without placing seams when seam placement is bypassed (spiral mode) or when
  `apply_objects` skips an object because its visibility is absent.
- `seam_placement/precise_seam/{insert,weak,weak/apply}.rs` and
  `precise_seam.rs`: pass the shared warnings state through strong/weak
  extraction and apply the fully-blocked tail; `extract.rs` retains only
  `discarded_fragments` (used by `failed_types` and `reached`).
  `seam_candidates.rs` and `seam_placement/alignment/preparation.rs` thread
  the warnings reference into candidate generation.
- Spiral vase: upstream `m_seam_placer.init` still runs with `spiral_mode` on
  (`SeamPlacer.cpp:2115-2147` does not inspect it), and live Native runs with
  spiral mode on still warn for no-effect, full-containment and fully-blocked
  modifiers (single plate `--pipe` and two-plate `--slice 0`). Ares evaluates
  those modifiers through `evaluate_without_placement` and discards the plans,
  leaving spiral G-code unchanged. The visibility early return in
  `apply_objects` is handled the same way with `evaluate_object_warnings`:
  visibility is absent only when the object's ModelPart/NegativeVolume mesh has
  no triangles, which normally also has no perimeter polygons, but the helper
  keeps modifier evaluation aligned with upstream even in that case.
- `seam_placement.rs::apply` returns `Option<String>`; `gcode_emit/orchestration.rs`
  records it with `SlicerContext::record_export_warning` after
  `check_export_warnings` and after the `Generating G-code` status, so the
  pipe record timing and pre-export queue lifecycle match upstream.
  `print/warnings.rs` adds `SlicingPreciseSeamWarning = 6`.
- `project_slice.rs` appends the current plate's pending export warnings to
  `ProcessedGCode.warnings`/`StreamedGCode.warnings` for API callers while
  keeping `SlicedPlate.warnings` (the CLI pre-export report/check input)
  without the current export warning. This mirrors the GUI/status callback
  notification timing while preserving the single-plate CLI report and
  strict exit code.
- Browser: `ares-wasm::SliceOutput` at this base has no warnings list and its
  status callback uses `set_status_callback` (warnings suppressed), so browser
  callers do not receive this warning through an existing warnings list;
  native API callers do receive it in `ProcessedGCode.warnings` /
  `StreamedGCode.warnings` and warning-enabled status callbacks. OrcaSlicer
  GUI shows it through a warning `SlicingStatus` notification, not
  `result.json`; the CLI `--pipe` warning record is the same status channel.

## Included and deferred behavior

Included:
- no-effect, full-containment, multiple-intersections and
  weak-blocked-whole-perimeter warning reasons, type-name masks, menu order,
  first-modifier naming and `(n in total)` counts, one combined warning per
  print, exact punctuation, and spiral-vase warning evaluation.
- Warning metadata (`NonCritical`, `SlicingPreciseSeamWarning = 6`,
  `warning_step = 2`), pipe timing, single-plate result.json/strict
  behavior, and two-plate carryover/strict behavior.

Deferred / unproven:
- `failed to process some intersections`: the Ares path
  (`extract.rs` `discarded_fragments` and `bind.rs` binding failures) exists
  and the source text/conditions are ported, but no Native input was built
  that triggers it; no test asserts an invented expectation.
- The log-only counters `failed_fragments` and `recovered_fragments`
  (`PreciseSeam.hpp:54-57`, `SeamPlacer.cpp:2221-2234`) and the
  `[PreciseSeamIntersectionFailed]`, `[PreciseSeamFragmentRecovered]`,
  `[PreciseSeamFullyBlocked]`, `[PreciseSeamNoEffect]` log summaries are not
  ported: `PreciseSeamWarnings` has no counter state, `SegmentExtraction` keeps
  only `discarded_fragments`, and `bind.rs::append_fragment` returns `bool` as
  before.
- Browser warnings-list exposure is not added in this slice; browser status
  callback warning delivery remains the existing status channel gap.
- No G-code changes: the warning slice only reads extraction state and adds
  the warning status/queue; seam geometry and G-code bytes stay identical.
