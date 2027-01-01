# Web notification host

Status: implemented host and migration of the five existing notices. Upstream:
OrcaSlicer 2.5.5 `src/slic3r/GUI/NotificationManager.{hpp,cpp}`.

## 1. Upstream boundary

- Levels are ordered by importance (`NotificationManager.hpp:207-234`):
  progress, hint, regular, print-info, print-info-short, important, warning, serious,
  error. `NotificationManager::sort_notifications` (`NotificationManager.cpp:3282-3292`)
  stable-sorts ascending by level, so the most important notifications sit at the
  bottom of the stack.
- Default fade times are `get_standard_duration` (`NotificationManager.hpp:1048-1062`):
  error 0 s, warning 0 s, important 20 s, progress 2 s, print-info-short 5 s,
  regular 10 s, print-info 10 s, hint 300 s, and the switch default 10 s (used by
  serious when a caller does not pass duration 0). Duration 0 means persistent until
  closed or cleared.
- Notification delivery (`NotificationManager.cpp:1899-1921`, `3112-3145`,
  `3294-3328`):
  - one notification per type by default; a new same-type notification replaces the
    existing one and moves it to the end of the stack;
  - `m_multiple_types` (`NotificationManager.hpp:1088-1100`: custom, plater warning,
    progress bar, print-host upload, simplify suggestion, validation warning, 3MF
    info) allows distinct texts of the same type, comparing texts after removing all
    whitespace (`PopNotification::compare_text`, `NotificationManager.cpp:1079-1088`);
  - slicing warnings group by warning message type; repeated warnings append a line
    (`PopNotification::append`, `NotificationManager.cpp:1069-1077`) except the
    precise-seam warning, which replaces its text. The current slice producer already
    groups messages by message type before handing them to the host.
- Links are a text callback (`NotificationData.hypertext`/`callback`); native
  callbacks return false so clicking a link does not close the notification. The
  close button is independent and always closes the one notice.

## 2. Host model

`web/app/src/notifications/center.ts` owns the host state and is independent of
React. `NotificationCenter` exposes `publish`, `syncSource`, `close`, `dismiss`,
`pauseFade`, `resumeFade`, `closeType`, `clear`, `subscribe` and `getSnapshot`.

- **Levels.** `NotificationLevel` has the nine native levels. Each stored
  notification stores its level and optional fade duration; `defaultDurationMs`
  mirrors the table above. The stable sort is by level rank, then insertion sequence;
  publishing an update re-sequences the matched notification to the end.
- **Delivery.** `publish` implements the native matching rules:
  - default: match the first notification of the same type, replace its data and
    reschedule its fade;
  - `stack: true`: match the same type only when the whitespace-stripped texts are
    equal; otherwise add another notification;
  - `append: true` with `group`: match the same type and group, append the new text
    with a newline, move the matched notification to the end and reschedule its fade.
  - All direct notifications belong to no source and share the same `type` namespace.
- **Fade.** A positive `durationMs` (defaulted from the level when omitted) dismisses the
  notification when the timer expires, so its source callback runs just as for the close
  button and the source removes it from its state. Updating, closing or replacing a
  notification clears its old timer; `publish` restarts it. A pointer over the card
  (`pointerenter`) clears the timer, and leaving it (`pointerleave`) starts the full
  duration again (`NotificationManager.cpp:1117-1119`). The timer is injectable on
  `NotificationCenter` for deterministic unit tests; the app uses browser timers.
- **Close and links.** `dismiss(id)` calls the optional `onClose` callback and then
  removes the notice; `close(id)` only removes it. `closeType(type)` removes all
  notices of a type, and `clear()` removes everything. The host renders `link` as the
  existing `.notification-link` button and does not close the notice when the link is
  clicked. A notification can set `closable: false` where the current browser notice
  has no close button yet; new notices default to closable.
- **Source sync.** State-derived notices call `syncSource(sourceId, inputs)`. Each
  input has a stable key within that source. Existing keys keep their notification id
  and sequence while updating content; keys no longer present are removed. This keeps
  derived notices from flickering or losing their order when unrelated app state
  changes. Closing a derived notice is handled by its source's dismissal/callback, as
  with the existing notices.

## 3. Existing notices moved into the host

`web/app/src/shell/NotificationHost.tsx` is mounted once in `Shell`; the five old
component files are removed and `web/app/src/notifications/sources.tsx`
(`useNotificationSources`) synchronizes their state into the host. Source ids are
`load-warning`, `tower-notices` and `slice-notices`; live validation uses its own
`live-validation` source (`web-live-validation.md`). Texts, test ids, attributes,
roles and close behavior are unchanged.

| Source | Type | Level / role | Test id / attributes | Close |
| --- | --- | --- | --- | --- |
| `LoadWarning` (`state.loadWarning`) | `load-warning` | warning, `alert` | `load-warning` | clears `loadWarning` |
| `TowerNotices` (`state.wipeTowerNotices`) | `wipe-tower-notice` per id | notice level (`regular`/`warning`), warning is `alert`, regular is `status` | `wipe-tower-notice`, `data-level`, `data-plate`, `data-overlaps-objects` | removes that tower notice |
| `SliceWarnings` (slice result warnings) | slicing warning, slice error | warning / serious / error, `status` | `slice-warning`, `data-kind`, `data-level`, `data-message-type` | dismisses that notice for the current slice result |
| `SliceConflictNotice` (slice path conflict) | `slice-conflict` | warning, `status` | none | not closable yet |
| `SliceCheckNotice` (slice G-code check) | `slice-check` | error, `alert` | `slice-check-notice` | not closable yet |

`SliceWarnings` keeps its existing grouping: slicing warnings group by `messageType`,
a non-validation error result keeps its `Error:` card, and `Jump to …` links select
the target and navigate to Prepare without closing the card. Validation warnings and
validation errors come from the live validation source instead. Dismissal is
remembered per result object and cleared by a new result. The host renders all notices
in its `.notifications` region; the region stays click-through (`pointer-events: none`)
so the gaps between cards pass clicks to the viewer, while each card itself catches the
mouse (`pointer-events: auto`) so hovering pauses its fade timer and its links/buttons
remain clickable.

## 4. Deferred

The host is the base for the later notification slices; live validation is
described in [web-live-validation.md](web-live-validation.md). Later slices add
pre-slice compatibility and placement notices, exact G-code result notices/links,
sequence/export notices, object/simplify info, and repair notices.
Native types not yet surfaced keep their later slice behavior; the existing notice
texts and selectors do not change here.

## 5. G-code result, load and column notices

### Path conflict

`gcode_processor::PathConflict` carries the checker's ordered names, bottom Z,
and both object/instance identities (`object_ids`, `instance_ids`). The layer is
set in the viewer (`GCodeViewer.cpp:1860-1861`): the WASM adapter writes `layer`
using the loaded `ViewerImpl::get_layer_id_at(bottom_z_mm)` port
(`crates/ares-vgcode/src/viewer/queries.rs`) when it serializes the conflict; the
core conflict itself has no layer. The browser renders `Serious warning:\nConflicts
of G-code paths have been found at layer <layer>, Z = <height:.2f>mm. Please
separate the conflicted objects farther (<name1> <-> <name2>).` at serious level,
with `Jump to [<second name>]` selecting the second conflict instance (falling
back to its object) on Prepare, and a close button. The notice belongs to the
completed slice result.

### G-code check notices

Each G-code check produces its own closable error notice with the `Error:\n`
prefix: max print height, plate boundaries, bed first-layer incompatibility
(`Click for more.` opens `https://wiki.bambulab.com/en/general/filament-guide-material-table`),
multi-extruder printable range (one notice with newline-joined lines per
extruder; BBL only `Click here to regroup` opens the grouping dialog), and
multi-extruder printable height (joined lines plus `Open wiki for more
information.` as plain text). The notices use `slice-check-notice` and stack
separately by kind. The bed incompatibility keeps only the dedicated
`BBLBedFilamentIncompatible` notice; native's accidental duplicate
`SlicingError` from the following fallback branch is not mirrored.

### Load notices (L1, L3, L4)

- Invalid 3MF values (`Plater.cpp:9466-9481`) are an error-level, persistent,
  closable `load-warning` notice (`Invalid values found in the 3MF:...`), separate
  from substitution information.
- Substitutions (`GUI.cpp:427-474`) open the modal information dialog with the
  native title and body (`The configuration file "<name>" was loaded, but some
  values were not recognized.`; each changed option lists key, label, old and new
  value). `Scene.substitutedSettings` now carries `{ key, oldValue, newValue }`
  so the browser can build the table; labels come from `configDefs`.
- An invalid configuration of an opened G-code file (`Plater.cpp:18262-18290`,
  `m_gcode_settings_loaded`) has no route in Ares yet; the browser does not show
  that warning.
- Import Configs (`MainFrame::load_config_file`, `MainFrame.cpp:4044-4092`) uses
  `PresetBundle::import_presets` (`PresetBundle.cpp:2588-2790`): core parses the
  batch, skips files it cannot read or that yield no valid preset, and returns the
  imported count; the page only shows the modal `Import result` dialog with
  `There is 1 config imported. (Only non-system and compatible configs)` or
  `There are N configs imported. (Only non-system and compatible configs)`, plus
  `Hint: Make sure you have added the corresponding printer before importing the
  configs.` when the count is 0.

### Column notices

`ToolErrorNotice`, `ObjectInfoNotice`, `FixModelNotices`, `SimplifyNotices`,
`ExportNotice` and `PresetLoadNotice` are synchronized into the host as
`tool-error`, `object-info`, `fix-model`, `simplify-*`, `export-notice` and
`preset-load-notice` sources. They sort with every other notification by level
and insertion sequence. Existing texts, test ids, attributes, close behavior and
links are preserved: object info keeps `data-warning` and `(Repair)`; Simplify
keeps its suggestion link and dismissals; Export keeps its warning card;
Preset Load stays non-closable; Tool Error clears on close. The Fix Model
result and painting-removed notices are separate PrintInfoShort/PrintInfo
notices, described below. `NotificationHost` still accepts optional children for
callers that need to place extra content in the stack.

## 6. Sequence, arrange/orient and export notices

- **Print By Object (V15).** When the effective process `print_sequence` changes to
  `by object` (`Plater.cpp:21618-21632`, `NotificationManager.cpp:3475-3496`), a
  closable PrintInfo notification (`seq-print-info-notice`, 10-day duration) shows
  `Print By Object:\nWe suggest using auto-arrange to avoid collisions when printing.`
  Changing the sequence away closes it; closing it keeps it closed until the sequence
  changes away and back. The effective value comes from the process draft, the selected
  preset's composed values, or project overrides/settings; no per-plate sequence UI is
  added here.
- **Arrange/orient warnings (V16).** Core arrange and orient no longer turn locked-plate
  warnings into errors or drop zero-size/no-arrangeable warnings. They push the native
  texts (`No arrangeable objects are selected.`, `All the selected objects are on a
  locked plate.\nCannot auto-arrange these objects.`, `This plate is locked.\nCannot
  auto-arrange on this plate.`, `Object <name> has zero size and can't be arranged.`,
  `All the selected objects are on a locked plate.\nCannot auto-orient these objects.`,
  `This plate is locked.\nCannot auto-orient on this plate.`) into a session notice
  channel; `PlaterLayout.plateInfoNotices` carries them once. The browser shows the
  last notice as a closable warning (`plate-info-notice`, 0 s), clears it at the start
  of the next arrange/orient, and leaves unexpected failures in the status bar.
- **Export finished (L5).** Local G-code export shows a closable Regular notification
  (`export-finished-notice`, 20 s) with `Exported successfully\n<filename>`
  (`Plater.cpp:13539-13546`, `NotificationManager.cpp:2322-2328`). The next export
  replaces it, the next slice start clears it, and new projects clear it. There is no
  folder-open or eject action in a browser.

## 7. Simplify suggestion, cut connectors and object info

- **Simplify suggestion.** Core decides the limit on the loaded mesh:
  `ProjectObject::simplify_suggestion` is true for an object with exactly one
  volume whose `mesh().triangles().len() >= 1_000_000` (`GLGizmoSimplify.cpp:114-129`;
  admesh `its.indices` holds one element per triangle, `admesh/stl.h:233`).
  `SceneObject.simplifySuggestion` carries the core result for projects and STL
  scenes; the page never counts triangles, and reads `volumes[0].id` because the
  flag is only true for a single-volume object. Each matching object gets its own
  persistent PrintInfo notice (`simplify-suggestion`, `stack: true`, 0 s,
  closable) with the native text and `Simplify model` link; the link selects the
  object, opens Simplify, and closes that object's notice. The notice is removed
  when the object leaves the scene or Simplify applies.
- **Cut connectors.** `ProjectObject::has_connectors` reports whether any volume
  carries cut connector information (`ModelObject::has_connectors`), and
  `SceneObject.hasCutConnectors` carries it to the page. When a load adds an
  object with `isCut`, `hasCutConnectors` and more than one volume, the page
  publishes the `UpdatedItemsInfo` PrintInfo notice (`updated-items-notice`,
  10 s, closable) with the native singular/plural text
  `%d object was loaded as a part of cut object.` /
  `%d objects were loaded as parts of cut object.` (`GUI_ObjectList.cpp:4172-4183`,
  `NotificationManager.cpp:1396-1405`). This is the only info-row type the
  original pushes: 2.5.5 calls `push_updated_item_info_notification` only for
  `CutConnectors`. While the notice is still visible, another loaded cut object
  is added to its count and its fade timer restarts, matching
  `NotificationManager.cpp:3096-3110`; closing or letting it fade forgets the
  count.
- **Object info.** `object-info-notice` follows `Plater::show_object_info`
  (`Plater.cpp:23756-23852`, `NotificationManager.cpp:3436-3473`). Its text,
  rows, object/part/multi counts, mesh error block, `data-warning`, and
  `(Repair)` link match the original. It is a PrintInfo notice for a damaged
  mesh too, with the warning border and text colour from `data-warning` rather
  than a raised level; it lasts 10 days (`BBL_NOTICE_MAX_INTERVAL`, 864,000,000 ms), is
  closable, and reappears on the next selection or movement. Core formats the
  numbers in millimetres and cubic millimetres, or inches and cubic inches when
  the page passes `useInches` (`use_inches`): size and volume multiply by
  `0.0393700787` and its cube and use the same ostream formatting. The notice is
  hidden while Preview or the assembly view is active without being closed;
  returning to Prepare shows the same notice. An object with several copies,
  fully selected, shows no object info; selecting one copy shows its size.
## 8. Fix Model result and painting-removed notices

`fixModelNotices` is replaced by two host notices built from the existing core
`FixModelReport` fields, with no second message beside them:

- **CgalFinished.** `FixModelReport::message()` (`GUI_ObjectList.cpp:6555-6589`)
  is shown as one closable PrintInfoShort notice (`fix-model-notice`,
  `data-level="print-info-short"`, 5 s): repaired objects, failed objects with
  reasons, unchanged objects, or `Repairing was canceled` when no block exists.
- **Painting removed.** `FixModelReport::painting_notice()`
  (`Plater.cpp:22354-22360`) is a separate closable PrintInfo notice
  (`painting-removed-notice`, `data-level="print-info"`, 10 s) with
  `Custom supports and color painting were removed before repairing.` It is
  shown beside the CgalFinished result, not instead of it. Both use distinct
  notification types, so replacing one never drops the other; each close button
  clears only its own state field.

## 9. Open rows from the notification inventory

These are the rows still open on this branch, with the native text and source
line and what is missing. None of them needs a printer connection or a cloud
account.

- **L2, published settings skipped / filament slots changed.** Text
  `Some published settings could not be applied:\n-<key>...` and
  `Some filament slots were changed:\n-<replacement>...`; source
  `Plater.cpp:9651-9678`, `NotificationManager.cpp:3407-3411`. Core only detects
  `orca_published` for splitting; it has no published-3MF overlay producer for
  `skipped_keys` or `material_replacements`.
- **L4, invalid configuration while loading a file.** Text
  `Failed loading file "<path>". An invalid configuration was found.\n<exception>`;
  source `Plater.cpp:18262-18290` (`m_gcode_settings_loaded`). Ares has no
  G-code-file settings-load route, so this notice has no route yet.
- **S1, live slicing warning and grayed state.** Text
  `Warning:\nIt seems object <name> has floating regions. Please re-orient the object or enable support generation.`
  (or floating cantilever); source `Plater.cpp:13259-13266,13315-13350`. The
  browser shows completed-slice warnings only; no live `onStatus` warning or
  grayed-after-slicing state, and core does not produce the upstream
  `LargeOverhang` text.
- **S2, live empty-layers warning and grayed state.** Text
  `Warning:\nThe object has empty layers between <from> and <to> and can’t be printed.`;
  source `Plater.cpp:13259-13266,13315-13350`. Same missing live/grayed state.
- **S3, live exclusion-volume/precise-seam warnings and grayed state.** Text
  `Warning:\nA G-code move intersects a collision volume for extruder <n>. This may cause a printer collision.`;
  source `Plater.cpp:13259-13266,13315-13350`. Same missing live/grayed state;
  the precise-seam warning producer is still deferred.
- **S11, `GcodeOverlap`.** Text `Warning:\nG-code path overlap`; source
  `NotificationManager.cpp:3580-3596`. 2.5.5 has no caller or producer for it,
  and Ares adds no route.
- **S15, reused toolbar-conflict text.** Text
  `Error: Please close all toolbar menus first`; source `GLGizmosManager.cpp:483-488`,
  `PrintInfo` 10 s under the same notification type as painting removal. Fix
  Model, Simplify and object order now keep this guard and notice; the native
  replace-file routes are not present in the browser.
- **S18, arrange progress notice.** Text `Arranging...`; source
  `ArrangeJob.cpp:685-686`. The browser keeps the status-bar spinner instead of a
  Regular notification; this is accepted as a progress-surface difference.
