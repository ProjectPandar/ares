# Speed Dial / action search — original 2.5.5 reference table

Source read for this table: `OrcaSlicer/src/slic3r/GUI/SpeedDialDialog.cpp` (547 lines) and `.hpp`,
`ActionRegistry.cpp` (1070) and `.hpp` (261), `NativeCommands.cpp` (680) and `.hpp`, `GUI_Factories.cpp:645-711`,
`MainFrame.cpp:192-232, 809-815, 842-857, 922-927, 3645, 3752`, `KeyChord.cpp:185-220`,
`Shortcuts.cpp:185-186, 303-315, 385-386`, `GUI_App.cpp:2870-2871, 5038-5041, 9194-9206`,
`Preferences.cpp:1830-1844`, `AppConfig.cpp:1767-1780`, `AppConfig.hpp:57-60`,
`OrcaSlicer/resources/web/dialog/SpeedDial/{index.html,speeddial.js,style.css,speeddial.test.js}`,
`OrcaSlicer/resources/web/js/fuzzy-search.js`, `Widgets/WebViewHostDialog.cpp:250-260`.
Ares paths below are relative to `web/app/src/`.

## 1. Opening, closing, and state across reopen

- **Key.** The only global key is `Shortcut::SpeedDial`, default bare `WXK_SPACE`, context `GLOBAL`
  (`Shortcuts.cpp:186`; `Shortcuts.hpp:25-57`). It is configurable under AppConfig key `speed_dial`.
  The menu items “Open Speed Dial” (`MainFrame.cpp:3645`, `:3752`) call `open_speed_dial()` directly and do
  not check the enable flag.
- **Enable flag.** `enable_speed_dial` defaults to true when absent (`GUI_App.cpp:2870-2871`) and has a
  Preferences checkbox “Open the Speed Dial from the keyboard” (`Preferences.cpp:1830-1833`). The keyboard
  path returns early when the flag is false (`MainFrame.cpp:923`).
- **Which contexts open it.** `MainFrame::EVT_CHAR_HOOK` (`MainFrame.cpp:809-815`) passes the key to
  `handle_global_shortcut` (`MainFrame.cpp:842-927`), which runs on every page; there is no Prepare/Preview
  test. Therefore Space opens it on Prepare and Preview, and on Device/Home/etc. when focus is not in a
  text/webview/control that owns Space. The handler defers opening with `CallAfter` (`:925-926`).
- **Which contexts do not open it.**
  - Text field focused: `chord.edits_text() && focus_is_text_field(focus)` returns false before shortcut
    lookup (`MainFrame.cpp:842-845`). `focus_is_text_field` covers `wxTextEntryBase`, `wxWebView`, and
    native spin controls (`:192-201`); Space is an editing key because `KeyChord::edits_text()` returns true
    for every non-menu-accelerator chord (`KeyChord.cpp:190-195`). So a webview (including the Device web
    page) also consumes Space as text input.
  - A focused control that activates with Space: `focus_keeps_space` returns true for custom `Button`,
    `StaticBox`, and stock `wxControl` except `Notebook` (`MainFrame.cpp:216-230`; check at `:923`). Canvases
    and panels fall through to opening; the notebook itself does not keep Space.
  - An ImGui popup or active ImGui text input on the focused scene canvas: `focused_canvas_imgui` asks
    `imgui->owns_key(chord)`, true when `modal_popup_open()` or `edits_text() && text_input_active()`
    (`MainFrame.cpp:846-848`; `ImGuiWrapper.cpp:2190-2193`). A plain open gizmo is not itself an exclusion;
    only its modal popup or active text input is.
  - A modal dialog open: no explicit modal test exists in `MainFrame`/`SpeedDialDialog`; the modal owns
    focus, so its Space is not delivered to `MainFrame`'s char hook. The Speed Dial itself hides when
    another window becomes active (`SpeedDialDialog.cpp:169-173`, `:176-186`). `not found` for any separate
    “dialog open” flag.
- **What closes it.**
  - Focus loss: `wxEVT_ACTIVATE` with `!active` calls `schedule_hide()`, which starts a one-shot
    `kHideSettleMs = 150` timer only while shown (`SpeedDialDialog.cpp:55, 176-186, 242-246`). When it fires,
    `speed_dial_should_hide(IsShown(), is_active())` hides only if shown and still inactive
    (`SpeedDialDialog.cpp:144-153, 248-265`). Re-activation stops the timer (`:183`), so a shorter focus bounce
    does not dismiss it. On GTK `is_active()` uses `gtk_window_is_active` (`:248-256`).
  - Escape: the page's document keydown handler (`speeddial.js:1617-1687`): if the favourite context menu is
    open, Escape closes only that menu (`:1618`); in the `percent`/`tab` phase it calls `exitPhase()` back to
    commands (`:1675-1677`); in commands with a non-empty query it clears the query and stays open
    (`:1677-1678`); with an empty query it sends `close_page` (`:1679`). `WebViewHostDialog` handles
    `close_page` with `Close()` (modal: `EndModal`) (`WebViewHostDialog.cpp:250-260`).
  - Running an action: mode-switch confirmation runs while the dial is still up; a cancel also leaves the
    dial dismissed by the modal activation (`SpeedDialDialog.cpp:470-492`). After that `run_action` calls
    `EndModal` or `Hide()` (`:495-498`), optionally shows the plugin run confirmation (`:500-509`), and
    schedules `ActionRegistry::run` with `CallAfter` (`:511-524`). `open_wiki` calls `Hide()` before opening
    the browser (`:527-534`). The dialog is otherwise a reused hidden window; `GUI_App::open_speed_dial`
    creates it once and calls `request_show()` (`GUI_App.cpp:9194-9206`); `recreate_GUI` destroys and nulls it
    (`GUI_App.cpp:5038-5041`).
- **State kept on reopen.** C++ keeps the dialog instance, `m_page_ready`, and the `ActionRegistry` pool.
  `request_show()` stops a pending hide timer, recomputes the centered position over the main frame on every
  open, and if already shown only raises, refocuses the webview, and repaints; otherwise it shows, raises,
  reshapes, sends actions when ready, and refocuses (`SpeedDialDialog.cpp:267-301`). The page resets on every
  `list_actions` payload: `phase = "commands"`, `tabOptions = []`, `query = ""`, `sel = {zone:"list", i:0}`,
  `resetHover()`, `builtKey = ""`, clears the input, resets scroll, and focuses the input
  (`speeddial.js:789-812`). Persisted state comes from the payload: favourites order, recents (last launched),
  action frecency counters, `user_mode`, and `tooltip_expanded` (`SpeedDialDialog.cpp:536-546`;
  `speeddial.js:727-735, 789-806`). `phaseEnteredAt` is zeroed on exit and not restored.

## 2. Window parts, sizes, states, and all UI texts

Top to bottom in `index.html:12-35`: `#favEyebrow` (hidden unless a favourite tile is selected), `#favBar`
(hidden when no visible favourites), `.dial-head` (search icon, input with ghost-completion overlay,
clear button, `#count`), `#list`, `#detail` footer. There is no separate tab strip inside the window; “Go
to tab...” is a second phase that replaces the list with notebook pages.

- **Sizes.** Fixed width `kPopupWidth = 540` DIP; minimum `kPopupMinHeight = 60`; creation/positioning maximum
  constant `kPopupMaxHeight = 282` (`SpeedDialDialog.cpp:50-53`, `:189-192`, `:221-240`). The live height is
  reported by the page as `launcher` height and clamped in `resize_to_content()` to
  `max(60, floor(screen_client_height * 0.85))` DIP, not to 282 (`SpeedDialDialog.cpp:362-386`;
  `speeddial.js:1428-1446`). The list itself is capped at 5 rows plus 30% peek: `calc(5 * 44px + 0.3 * 44px
  + 4px)` = 237.2 CSS px, with 44 px rows and 30 px section headers (`style.css:228-244, 247-260, 275-284`).
  Window is borderless, no taskbar, float-on-parent, shaped with 7 px corners (`SpeedDialDialog.cpp:155-211,
  412-449`). Position is centered on the main frame's screen rect and clamped to the display work area
  (`:144-153, 221-240`); DPI change re-centers and reshapes (`:451-458`). The webview's browser accelerator
  keys (Ctrl +/-/0, Ctrl+wheel zoom) are disabled (`:196-198`).
- **States.**
  - Commands phase, empty query: recents first under `Recent`, then all remaining actions grouped by
    category (alphabetical category, incoming frecency order inside each group), section headers, no result
    count (`speeddial.js:547-565, 572-620, 1177-1220`; `commandSections` emits headers). If the pool is empty,
    list shows `No actions yet` and hides the count (`:1186-1192`).
  - Commands phase, typed query: unified ranked results across commands/plugins/settings, no section headers,
    count shows `Matching actions: N`; empty result shows `No actions match (Total: N)` and hides the count
    (`speeddial.js:452-457, 1177-1195`). Row title/eyebrow match ranges are wrapped in `<mark>`
    (`:853-873, 1021-1066`). English-alias hits show an English name hint and/or English breadcrumb
    (`:165-190, 1028-1044`). Settings above the current mode carry a mode badge (`:655-670, 1045-1052`).
  - Favourites bar: visible favourite tiles only (dead ids dropped, duplicates collapsed), horizontal scroll,
    numbered corner badge 1..9,0, selected outline, selected title in the eyebrow above the bar
    (`speeddial.js:417-445, 892-941, 991-998`; `style.css:23-84`). Right-click opens `Move left` / `Move
    right` / `Unpin` context menu (`speeddial.js:943-990`). Ctrl/Cmd+B toggles the highlighted action;
    Alt/Option+digit launches the visible favourite slot (`:1630-1655`).
  - Favourites full: `ActionRegistry::set_favourite` refuses an 11th pin (`ActionRegistry.hpp:195`;
    `ActionRegistry.cpp:724-741`), C++ sends `favourite_full` with limit 10, the page removes the optimistic
    pin, re-renders, and flashes `Favorites are full (10 max)` for 2.5 s (`SpeedDialDialog.cpp:330-338`;
    `speeddial.js:819-827, 1448-1463`).
  - Layer percentage phase (`input === "percent"`): placeholder `Go to layer % (0-100)`; list empty state is
    `Enter a layer percentage (0-100)`, or `Go to %s% of the layer range` echoing the typed query; valid
    Enter runs the action with the numeric string, invalid/out-of-range Enter is a no-op
    (`speeddial.js:1264-1267, 1504-1511, 1526-1533`).
  - “Go to tab” phase (`input === "tab"`): placeholder `Go to tab`, fetches notebook tabs asynchronously;
    count `Tabs: N` or `Matching tabs: N`; empty list `No tabs` or `No tabs match`; rows have no pin and
    show the page icon; English-title hits show a hint; a list click within 500 ms of entering the phase is
    ignored as the tail of the opening double-click (`speeddial.js:110-111, 460-493, 773-776, 1220-1262,
    1534-1542`; `SpeedDialDialog.cpp:350-360`).
  - Detail footer: shown in commands phase only when the hovered/selected action has a description or wiki
    flag; description clamped to 6 lines; `Wiki (F1)` button when wiki; description actions get the
    expand/collapse arrow (`speeddial.js:1280-1372`; `style.css:466-556`). `TOOLTIP_EXPANDED` is global and
    persisted; collapsed hides description and wiki for actions that have a description, wiki-only actions
    keep the link (`speeddial.js:1339-1370`).
  - Hover preview: footer follows the pointer only after it rests 150 ms, capped at 1000 ms, ignoring <6 px
    jitter; keyboard arrows take the footer back and reset hover (`speeddial.js:30-38, 1292-1338,
    1663-1668`).
- **All `speed_dial_ui_strings()` keys** (`SpeedDialDialog.cpp:98-142`):

| key | English value |
| --- | --- |
| `sd_action_from` | `%s from %s` |
| `shortcut_alt` | platform Alt prefix (`GUI::shortkey_alt_prefix()`) |
| `shortcut_ctrl` | platform Ctrl prefix (`GUI::shortkey_ctrl_prefix()`) |
| `sd_search` | `Search actions` |
| `sd_clear` | `Clear` |
| `sd_recent` | `Recent` |
| `sd_plugins` | `Plugins` |
| `sd_other` | `Other` |
| `sd_no_match_total` | `No actions match (Total: %s)` |
| `sd_no_actions` | `No actions yet` |
| `sd_no_tabs_match` | `No tabs match` |
| `sd_no_tabs` | `No tabs` |
| `sd_result_count` | `Matching actions: %s` |
| `sd_result_count_all` | `Actions: %s` |
| `sd_tab_count` | `Tabs: %s` |
| `sd_tab_match_count` | `Matching tabs: %s` |
| `sd_favs_full` | `Favorites are full (%s max)` |
| `sd_go_to_pct` | `Go to %s%% of the layer range` |
| `sd_enter_pct` | `Enter a layer percentage (0-100)` |
| `sd_go_layer_ph` | `Go to layer %% (0-100)` |
| `sd_go_tab_ph` | `Go to tab` |
| `sd_fav_slot` | `Favorite %s (%s)` |
| `sd_pin_fav` | `Pin to favorites (%s)` |
| `sd_unpin_fav` | `Unpin from favorites (%s)` |
| `sd_move_left` | `Move left` |
| `sd_move_right` | `Move right` |
| `sd_unpin` | `Unpin` |
| `sd_mode_advanced` | `Advanced` |
| `sd_mode_expert` | `Expert` |
| `sd_mode_develop` | `Developer` |
| `sd_wiki_f1` | `Wiki (F1)` |
| `sd_no_wiki` | `No wiki page for this action` |
| `sd_show_details` | `Show details` |
| `sd_hide_details` | `Hide details` |

Native-only strings not in that table: `Web view is unavailable.` (`SpeedDialDialog.cpp:194`); mode names
`Simple`/`Advanced`/`Expert`/`Developer` (`:64-72`); `"%s" is a Developer setting. Enable Developer mode to
edit it?` / `Developer setting` (`:476-480`); `"%s" is a %s setting. Switch from %s mode to %s mode to edit
it?` / `Switch settings mode` (`:484-488`); `Run "%s"?` / `Run plugin` / `Don't ask again for this action`
(`:501-503`). Static HTML also has `<title>Speed Dial</title>` and the clear button's initial aria-label
`Clear search` (`index.html:6, 25`), overwritten by `sd_clear` during `OnInit` (`speeddial.js:1567-1568`).
Native command result messages are in `NativeCommands.cpp` (for example `Open the 3D view first.`,
`Select an object first.`, `Plates are a filament (FFF) feature.`, `Unknown command.`, `:54, 70-74, 677`).

## 3. Keyboard

All page keys are handled by the document `keydown` listener (`speeddial.js:1617-1687`); the search input
is focused by the host/page on open and after phase changes (`SpeedDialDialog.cpp:80-91, 288-292`;
`speeddial.js:1556, 1530, 1541, 1553`).

| Key / chord | Commands phase | Percent phase | Tab phase |
| --- | --- | --- | --- |
| F1 | Opens wiki for hovered/selected action, else flashes `No wiki page for this action`; `preventDefault` | `preventDefault`, no action | `preventDefault`, no action |
| Tab | If ghost completion active and no Alt/Ctrl/Meta/Shift: accept suffix and keep selection | default focus traversal | default focus traversal |
| Shift+Tab | Left alone (focus traversal) | default | default |
| Ctrl/Cmd+B | Toggle pin on selected list/fav action; `preventDefault` | ignored | ignored |
| Alt/Option+digit (1..9, 0=10th) | Launch visible favourite slot if present; `preventDefault`; physical `e.code` preferred over `e.key` | ignored | ignored |
| ArrowDown | Move selection down; wraps list bottom to list row 0; from fav bar goes to list row 0; `preventDefault` | caret in input (returns early) | Move selection down in tab list; `preventDefault` |
| ArrowUp | Move up; at list top goes to fav bar row 0 if favourites exist, else wraps to last list row; `preventDefault` | caret in input | Move up in tab list; `preventDefault` |
| ArrowLeft / ArrowRight | In fav zone: move within fav bar clamped; in list zone: caret movement in input | caret in input | caret movement in input (selection only via Up/Down) |
| Enter | Activate selected action: immediate run, or enter percent/tab phase for two-phase actions; `preventDefault` | Run `Go to layer` with trimmed query only if parseFloat is finite and 0..100; `preventDefault` | Jump to selected tab; `preventDefault` |
| Escape | If context menu open, close menu only; else if query non-empty, clear query and selection, stay open; else send `close_page`; `preventDefault` | Exit phase to commands, clear query, focus input; `preventDefault` | Exit phase to commands, clear query, focus input; `preventDefault` |
| Printable text | Typed into focused search input; input event sets query and resets selection to list 0 | Same; query is the percentage text | Same; query filters tabs |
| Click clear button | Reset query/selection/phase input; focus input | Same | Same |
| Mouse move on row/tile | Schedules footer preview after 150 ms rest (1000 ms cap, 6 px jitter); does not change selection | ignored (no rows) | ignored |
| Mouse click row / fav tile | Selects and activates/runs (or enters phase); tab row click ignored for first 500 ms after entering tab phase | none | Selects and jumps to tab (after grace period) |
| Right-click fav tile | Opens Move left / Move right / Unpin menu | hidden | hidden |
| Mouse leave launcher | Clears hover preview | clears hover | clears hover |
| List scroll | Commands phase only: appends next window of rows | none | none |

Note: the context menu Escape check runs before everything else; while the menu is open, other keys still
reach the normal handler. Tab rows use the same `nextSel` wrapping as the commands list but with `favLen =
0`; percent phase returns before arrow navigation so arrows edit the input. `runJumpToLayer` silently ignores
empty, non-finite, and out-of-range values (`speeddial.js:1504-1511`).

## 4. Search rule

Implementation: `SEARCH_FIELDS` (`speeddial.js:137-149`), `searchFields` (`:192-208`), `fieldMatchScore`
(`:210-229`), `queryTokens` (`:231-235`), `matchFields` (`:245-259`), `mergeRanges` (`:261-289`),
`searchActions` (`:292-368`), `markedText` (`:853-873`), shared `NormText`/`FuzzyRangesNorm` in
`resources/web/js/fuzzy-search.js`.

- **Fields compared.** For each action: `title` weight 2000 (range `title`), `group` weight 1000 (`group`),
  `source` weight 0 (`source`), `full_label` weight 0 search-only (`null`), plugin category
  `T("sd_plugins")` weight 1000 (`plugin`), literal `plugin plugins` weight 1000 (`null`), then the English
  aliases `title_en` 2000 (`title_en`), `group_en` 1000 (`group_en`), `source_en` 0 (`source_en`),
  `full_label_en` 0 (`full_label_en`). Empty fields are skipped and cached on the action. English aliases are
  only sent by C++ when non-empty and different from the localized value (`ActionRegistry.cpp:444-465`).
- **Normalization.** `NormText(..., false)`: case-folded, accents stripped with NFD, typographic dashes
  U+2010..U+2015 folded to `-`, length-preserving fallback for one-to-many folds so highlight offsets stay in
  original text coordinates (`fuzzy-search.js:9-45`). Query and haystacks are normalized once per pass.
- **Phrase vs tokens.** The trimmed query is first matched as a whole phrase against a single field. If no
  field matches the whole phrase, the query is split on whitespace and every token must match some field;
  different tokens may match different fields. A one-word query whose token equals the phrase skips the
  token pass. Phrase scores add `SCORE_PHRASE = 10,000,000`; token scores sum per-token best field scores
  (`speeddial.js:292-342`). Empty query returns a copy of the incoming frecency-sorted pool.
- **Per-field score.** A whole-word `\b` match is tried first: score `1000 - match_start * 10`, marked
  contiguous. Otherwise `FuzzyRangesNorm` returns the smallest-span ordered subsequence: score `1000 -
  start * 10 - gaps * 10`, contiguous only when one range spans exactly the needle length. Field score adds
  `SCORE_CONTIGUOUS = 100,000` when contiguous, plus field weight (`SCORE_TITLE = 2000`,
  `SCORE_GROUP = 1000`, source/aliases 0) (`speeddial.js:52-55, 210-259`).
- **Ordering.** Descending score, then ascending title, then ascending id (`speeddial.js:346-352`). A mode
  keyword (`advanced`, `expert`, `developer`/`develop`, whole word, case/diacritic folded) is a union, not a
  filter: normal text matches stay ranked first, then unseen actions whose `mode` equals that mode are
  appended sorted by title/id. `simple` is not a keyword (`:672-687, 354-365`).
- **Marking.** Ranges are stored per action and per field in `matchIndex`; token ranges are merged and
  coalesced (`mergeRanges`). `markedText` wraps each range in `<mark>` for the title, the rendered eyebrow
  (`group` when present else `source`), plugin category, English hint (`title_en` or matched alias), and
  English breadcrumb (`group_en`/`source_en`). `full_label` matches never highlight a rendered field; they
  only make the action match (`speeddial.js:1021-1052`; `style.css:400-412`).
- **Three worked examples from `speeddial.test.js`.**
  1. `searchActions(pool, "layer")` on `c1` title `Layer Height` vs `s1` title `Go to layer (percent)`
     (`speeddial.test.js:89-102`): both phrase-match their title. `c1` has a whole-word match at start 0 →
     field score `1000 - 0 = 1000`, plus title weight `2000`, plus contiguous bonus `100000` = `103000`;
     `s1` has a whole-word match at start 6 → `1000 - 60 = 940`, plus `2000` + `100000` = `102940`; both add
     `SCORE_PHRASE = 10000000`, so `c1` (`10103000`) ranks above `s1` (`10102940`) by 60. Both are returned
     (`>= 2`), and `surface` ranks `c2` first (`:101-102`).
  2. `searchActions(perfectPool, "recent")` (`speeddial.test.js:134-150`): `recent` has group `Recent
     Projects`, a whole-word match at 0 → `100000 + 1000 + 1000 = 102000` plus phrase `10000000`;
     `set` title `Retraction Length` only fuzzy-matches `recent` (`r0 e1 c5 e12 n13 t15`, gaps `3+6+0+1 =
     10` → `1000 - 0 - 100 = 900`, non-contiguous → `0 + 2000 + 900 = 2900`) plus phrase. A contiguous
     header match therefore beats a scattered title match. `titleFirstPool` (`:143-150`) then shows a
     contiguous title (`2000` weight) beating an equally contiguous group (`1000` weight).
  3. `searchActions(crossPool, "speed acceleration inner")` (`speeddial.test.js:184-208`): the phrase is not
     contiguous in one field, so the token pass requires all three words. `acc` title `Inner wall` matches
     `inner` in the title and `speed`/`acceleration` in source `Process : Speed : Acceleration`, producing
     merged ranges `title = [[0,5]]`, `source = [[10,15],[18,30]]`; `quality inner` returns `[]` because no
     action has `quality` in any field; `speed inner` returns both `acc` and `spd` (`:196-208`). The
     whole-word preference also yields `orient` → `[[5,11]]` on `Auto-Orient` rather than a scattered pick
     (`:152-159`), and a very late fuzzy source match with negative score still counts (`:161-169`).

## 5. Actions

`ActionRegistry` builds actions from four sources: loaded plugin Script capabilities, loaded plugin Pages
capabilities, the static `NativeCommands` catalog, and dynamic families re-materialized at the top of
`snapshot()`: settings, live plates, and existing recent project files (`ActionRegistry.cpp:470-547,
768-935, 968-1040`). `CommandAction` ids are `orca_command:<catalog key>:orca` (`NativeCommands.cpp:134-159`);
the table below uses the catalog key as `id` and gives the full native action inventory (101 entries,
including 10 handy models). `always` means the action is present in every snapshot; the runner may no-op when
`plater()`/`mainframe()` is null as noted. Native catalog line references are to
`OrcaSlicer/src/slic3r/GUI/NativeCommands.cpp` unless another file is named. Ares mappings name functions in
`web/app/src`; “missing” means no equivalent function was found in `web/app/src`.

| id | title | group | when enabled | what Ares has |
| --- | --- | --- | --- | --- |
| `slice_and_preview` | Slice and Preview | Slice & Export | always; no-op without plater (`:175-184`) | `slicePlate` + `/preview` (`state/actions.ts`, `shell/TopBar.tsx`) |
| `go_to_layer` | Go to layer (percent) | Commands | always; input `percent`; no-op until slice result/layer slider exists (`:186-200`, `:83-112`) | `LayerSlider` jump dialog (layer number, not percent; `preview/LayerSlider.tsx`) |
| `go_to_tab` | Go to tab... | Commands | always; input `tab`; needs non-empty tab id (`:202-209`) | missing |
| `load_project` | Load Project | Commands | always; no-op without plater (`:211-215`) | `openProjectFile` (`state/loadFiles.ts`) |
| `save_project` | Save Project | Commands | always; no-op without plater (`:216-220`) | `saveProject` (`state/saveProject.ts`) |
| `save_project_as` | Save Project As | Commands | always; no-op without plater (`:221-225`) | `promptSaveProjectAs` (`state/saveProject.ts`) |
| `open_preferences` | Preferences | Commands | always (`:226-230`) | `PreferencesDialog` (`shell/PreferencesDialog.tsx`) |
| `mode_simple` | Mode: Simple | Mode | always (`:232-235`) | `setMode("simple")` (`state/appearance.ts`) |
| `mode_advanced` | Mode: Advanced | Mode | always (`:236-239`) | `setMode("advanced")` (`state/appearance.ts`) |
| `mode_expert` | Mode: Expert | Mode | always (`:240-244`) | `setMode("expert")` (`state/appearance.ts`) |
| `toggle_developer_mode` | Toggle Developer Mode | Mode | always; flips and saves `developer_mode`; Info message enabled/disabled (`:245-252`) | missing (only stored `developerMode` / `developerMode()` read in `state/persistence.ts`, `sidebar/presetSaveContext.ts`) |
| `export_gcode` | Export G-code | Slice & Export | always; no-op without plater (`:255-259`) | `exportGcode` (`state/gcodeExport.ts`) |
| `export_stl` | Export STL | Slice & Export | always; no-op without plater (`:260-264`) | `exportStl` (`state/exports.ts`) |
| `export_3mf` | Export 3MF | Slice & Export | always; no-op without plater (`:265-269`) | `exportGeneric3mf` (`state/exports.ts`) |
| `export_sliced_file` | Export Sliced File | Slice & Export | always; no-op without plater (`:270-274`) | `exportSlicedFile(false)` (`state/exports.ts`) |
| `export_all_sliced_file` | Export All Sliced Files | Slice & Export | always; no-op without plater (`:275-279`) | `exportSlicedFile(true)` (`state/exports.ts`) |
| `calib_temperature` | Temperature Calibration | Calibration | always; requires mainframe; switches to Prepare 3D view (`:284-285`, `:124-132`) | missing |
| `calib_max_volumetric` | Max Volumetric Speed Calibration | Calibration | same (`:286-287`) | missing |
| `calib_pressure_advance` | Pressure Advance Calibration | Calibration | same (`:288-289`) | missing |
| `calib_flow_ratio` | Flow Ratio Calibration | Calibration | same (`:290-291`) | missing |
| `calib_retraction` | Retraction Calibration | Calibration | same (`:292-293`) | missing |
| `calib_cornering` | Cornering Calibration | Calibration | same (`:294-295`) | missing |
| `calib_input_shaping_freq` | Input Shaping Frequency Calibration | Calibration | same (`:296-297`) | missing |
| `calib_input_shaping_damp` | Input Shaping Damping Calibration | Calibration | same (`:298-299`) | missing |
| `calib_vfa` | VFA Calibration | Calibration | same (`:300`) | missing |
| `view_top` | View: Top | View | always; no-op without plater (`:304-315`) | `Viewport.setView("top")` (`viewport/Viewport.ts`) |
| `view_bottom` | View: Bottom | View | same (`:304-315`) | `Viewport.setView("bottom")` |
| `view_front` | View: Front | View | same (`:304-315`) | `Viewport.setView("front")` |
| `view_rear` | View: Rear | View | same (`:304-315`) | `Viewport.setView("rear")` |
| `view_left` | View: Left | View | same (`:304-315`) | `Viewport.setView("left")` |
| `view_right` | View: Right | View | same (`:304-315`) | `Viewport.setView("right")` |
| `view_iso` | View: Isometric | View | same (`:304-315`) | `Viewport.setView("iso")` |
| `view_default` | View: Default | View | always; selects `plate` view and zooms to bed (`:316-324`) | `Viewport.setView("plate")` + `Viewport.zoomTo("bed")` |
| `view_fit_bed` | Fit Bed to View | View | always; zooms bed (`:325-330`) | `Viewport.zoomTo("bed")` |
| `view_toggle_perspective` | Toggle Perspective | View | always; next camera projection type (`:331-335`) | missing (camera is always `PerspectiveCamera`, `viewport/Viewport.ts:48`) |
| `reset_window_layout` | Reset Window Layout | View | always; no-op without plater (`:336-341`) | missing |
| `obj_delete` | Delete Selected | Object | plater + switches to Prepare 3D view + `!selection_empty` (`:343-345`, `:69-80`) | `deleteSelection` (`state/clipboard.ts`) |
| `obj_delete_all` | Delete All Objects | Object | plater + 3D view + `can_delete_all` (`:346-349`) | `deleteAllObjects` (`state/plates.ts`) |
| `obj_mirror_x` | Mirror X | Object | plater + 3D view + `can_mirror` (`:350-352`) | `mirrorInstance(target, 0)` (`state/plates.ts`) |
| `obj_mirror_y` | Mirror Y | Object | plater + 3D view + `can_mirror` (`:353-355`) | `mirrorInstance(target, 1)` |
| `obj_mirror_z` | Mirror Z | Object | plater + 3D view + `can_mirror` (`:356-358`) | `mirrorInstance(target, 2)` |
| `obj_split_objects` | Split to Objects | Object | plater + 3D view + `can_split_to_objects` (`:359-361`) | `splitToObjects` (`state/platerOps.ts`) |
| `obj_split_parts` | Split to Parts | Object | plater + 3D view + `can_split_to_volumes` (`:362-364`) | `splitToParts` (`state/platerOps.ts`) |
| `obj_center` | Center Selected on Plate | Object | plater + 3D view + `!selection_empty` (`:365-367`) | `centerObjects` (`state/plates.ts`) |
| `obj_drop` | Drop to Bed | Object | plater + 3D view + `get_selection().can_drop` (`:368-370`) | `dropObjects` (`state/plates.ts`) |
| `obj_fit_volume` | Scale to Fit Print Volume | Object | plater + 3D view + `can_scale_to_print_volume` (`:371-375`) | `scaleToFit` (`state/plates.ts`) |
| `obj_instances_up` | Increase Instances | Object | plater + 3D view + `can_increase_instances` (`:376-379`) | `changeInstances(object, true)` (`state/plates.ts`) |
| `obj_instances_down` | Decrease Instances | Object | plater + 3D view + `can_decrease_instances` (`:380-383`) | `changeInstances(object, false)` |
| `obj_arrange` | Auto-Arrange | Object | plater + 3D view + `can_arrange` (`:384-386`) | `arrange` (`state/arrange.ts`) |
| `obj_orient` | Auto-Orient | Object | plater + 3D view + `can_arrange` (`:387-391`) | `autoOrient` (`state/plates.ts`) |
| `add_primitive_cube` | Cube | Add Primitive | always; if plater switches to 3D view, loads Cube via object list (`:392-408`) | `addPrimitive("Cube")` (`state/primitiveSize.ts`) |
| `add_primitive_cylinder` | Cylinder | Add Primitive | same (`:392-408`) | `addPrimitive("Cylinder")` |
| `add_primitive_sphere` | Sphere | Add Primitive | same (`:392-408`) | `addPrimitive("Sphere")` |
| `add_primitive_cone` | Cone | Add Primitive | same (`:392-408`) | `addPrimitive("Cone")` |
| `add_primitive_disc` | Disc | Add Primitive | same (`:392-408`) | `addPrimitive("Disc")` |
| `add_primitive_torus` | Torus | Add Primitive | same (`:392-408`) | `addPrimitive("Torus")` |
| `add_primitive_text` | Text | Add Primitive | always; if plater switches to 3D view, opens text volume flow (`:409-418`) | missing |
| `add_primitive_svg` | SVG | Add Primitive | always; if plater switches to 3D view, opens SVG volume flow (`:419-427`) | missing |
| `add_handy_orca_cube` | Orca Cube | Add Handy models | always; loads `OrcaCube_v2.drc` + `OrcaPlug_v2.drc`, arranges (`:432-437`; `GUI_Factories.cpp:650-651`) | missing |
| `add_handy_orcasliced_combo` | OrcaSliced Combo | Add Handy models | always (`GUI_Factories.cpp:652`) | missing |
| `add_handy_orca_badge` | Orca Badge | Add Handy models | always (`GUI_Factories.cpp:653`) | missing |
| `add_handy_orca_tolerance_test` | Orca Tolerance Test | Add Handy models | always (`GUI_Factories.cpp:654`) | missing |
| `add_handy_3dbenchy` | 3DBenchy | Add Handy models | always (`GUI_Factories.cpp:655`) | missing |
| `add_handy_cali_cat` | Cali Cat | Add Handy models | always (`GUI_Factories.cpp:656`) | missing |
| `add_handy_autodesk_fdm_test` | Autodesk FDM Test | Add Handy models | always (`GUI_Factories.cpp:657`) | missing |
| `add_handy_voron_cube` | Voron Cube | Add Handy models | always (`GUI_Factories.cpp:658`) | missing |
| `add_handy_stanford_bunny` | Stanford Bunny | Add Handy models | always (`GUI_Factories.cpp:659`) | missing |
| `add_handy_orca_string_hell` | Orca String Hell | Add Handy models | always; post-load suggestion dialog for `min_width_top_surface` (`GUI_Factories.cpp:660, 686-710`) | missing |
| `plate_add` | Add Plate | Plate | FFF editor (`is_fff_plater`); also `can_add_plate`, else Info max reached (`:443-451`, `:52-54`) | `addPlate` (`state/plates.ts`) |
| `plate_duplicate` | Duplicate Plate | Plate | FFF editor + `can_add_plate`, else Info max reached (`:452-460`) | `duplicatePlate` (`state/plates.ts`) |
| `plate_delete` | Delete Plate | Plate | FFF editor + `can_delete_plate`, else Info only plate (`:461-469`) | `deletePlate` (`state/plates.ts`) |
| `plate_rename` | Rename Plate | Plate | FFF editor; opens `PlateNameEditDialog` (`:470-480`) | `renamePlate` (`state/menuCommands.ts`) |
| `plate_toggle_lock` | Toggle Plate Lock | Plate | FFF editor (`:481-490`) | `lockPlate` (`state/plates.ts`) |
| `plate_goto` | Go to Plate | Plate | FFF editor; clamps param to plate count, Info if none (`:491-508`) | `selectPlate` (`state/plates.ts`) |
| `sync_ams` | Synchronize Filament List from AMS | Printer | always; requires selected machine + plater, else Info connect printer (`:509-519`) | `syncPrinterAms` (`state/hubAms.ts`) |
| `preset_bundle` | Open Preset Bundle | Presets | always (`:520-523`) | missing |
| `sync_presets` | Sync Presets | Presets | always; requires signed-in user, else Info sign in (`:524-530`) | missing |
| `import_file` | Import 3MF/STL/STEP/SVG/OBJ/AMF | Import | always; no-op without plater (`:532-541`) | `importFiles` (`state/loadFiles.ts`) |
| `import_zip_archive` | Import ZIP Archive | Import | always; no-op without plater (`:542-546`) | `importZipFiles` (`state/loadFiles.ts`) |
| `import_configs` | Import Configs | Import | always; requires mainframe (`:547-552`) | `importPresetFiles` (`state/presets.ts`) |
| `export_stl_multi` | Export All Objects as STLs | Export | always; no-op without plater (`:554-558`) | `exportStl(null, true, …)` (`state/exports.ts`) |
| `export_drc_single` | Export All Objects as DRC (one file) | Export | always; no-op without plater (`:559-563`) | missing (FileMenu marks DRC unavailable) |
| `export_drc_multi` | Export All Objects as DRCs | Export | always; no-op without plater (`:564-568`) | missing |
| `export_toolpaths_obj` | Export Toolpaths as OBJ | Export | always; no-op without plater (`:569-573`) | `exportToolpathsObj` (`state/toolpathExport.ts`) |
| `export_config` | Export Preset Bundle | Export | always; requires mainframe (`:574-579`) | missing |
| `help_keyboard_shortcuts` | Keyboard Shortcuts | Help | always (`:581-584`) | `ShortcutsDialog` (`shell/ShortcutsDialog.tsx`) |
| `help_setup_wizard` | Setup Wizard | Help | always (`:585-588`) | `SetupWizard` (`wizard/SetupWizard.tsx`) |
| `help_open_config_folder` | Show Configuration Folder | Help | always (`:589-592`) | missing |
| `help_migrate_filament_presets` | Migrate Filament Presets | Help | always (`:593-596`) | missing |
| `help_troubleshoot` | Troubleshoot Center | Help | always (`:597-600`) | missing |
| `help_network_test` | Open Network Test | Help | always; modal dialog (`:601-605`) | missing |
| `help_benchmark_3d_scene` | Benchmark 3D Scene | Help | always (`:606-609`) | missing |
| `help_tip_of_the_day` | Show Tip of the Day | Help | always; no-op without plater (`:610-617`) | missing |
| `help_check_updates` | Check for Updates | Help | always (`:618-621`) | missing |
| `help_about` | About OrcaSlicer | Help | always (`:622-625`) | `AboutDialog` (`shell/AboutDialog.tsx`) |
| `open_wiki` | Open Wiki | Help | always; launches default browser (`:626-629`) | missing |
| `open_youtube` | Open YouTube Channel | Help | always; launches default browser (`:630-633`) | missing |
| `open_plugins` | Open Plugins | Plugins | always (`:636-639`) | missing |
| `refresh_plugins` | Refresh Plugins | Plugins | always (`:640-643`) | missing |
| `install_plugin` | Install Plugin | Plugins | always (`:644-647`) | missing |
| `install_local_plugin` | Install Local Plugin | Plugins | always (`:648-652`) | missing |
| `orca_setting:<opt_key>:<type>` | localized row label (else descriptive def label) | empty; source is breadcrumb `<Preset type> : <category> : <group>` | one per `sidebar().settings_index().all_options()` entry whose `setting_row_state` is visible, or whose hidden key has an `OptionStateRegistry::hidden_reason`; all modes included (`ActionRegistry.cpp:768-847`) | `SettingsSearchDialog` + `slicer.searchSettings` (`sidebar/SettingsSearchDialog.tsx`, `state/slicer.ts`; core `options/search.rs:97`) and `jumpToSetting` (`state/warningLinks.ts`) |
| `orca_plate_goto:<index>:orca` | `Go to Plate N` + optional ` (plate name)` | Plate | one per live plate in FFF editor (not only-gcode mode); rebuilt each snapshot (`ActionRegistry.cpp:849-894`) | `selectPlate` (`state/plates.ts`) |
| `orca_recent_project:<path>:orca` | file basename | Recent Projects | one per existing file in AppConfig recent projects, newest first; missing files skipped (`ActionRegistry.cpp:896-934`) | `openRecentProject` (`state/projectClose.ts`; Ares recent store is IndexedDB, not path-keyed) |
| `plugin_script_action:<capability>:<plugin_key>` | capability name (else plugin key) | empty; plugin kind displays `Plugins` | plugin loaded and Script capability enabled; live-added/removed on plugin events (`ActionRegistry.cpp:147-216, 470-544, 569-618`) | missing |
| `plugin_page_action:<capability>:<plugin_key>` | capability name (else plugin key) | empty; plugin kind displays `Plugins` | plugin loaded and Pages capability enabled; live-added/removed on plugin events (`ActionRegistry.cpp:218-273, 619-634`) | missing |

**Settings options as actions.** They are first-class actions, one per option in the live all-modes settings
index; there is no fixed count (it follows current printer technology/config, layout, and extruder expansion;
Ares builds its equivalent catalog from `PROCESS_PAGES`/`FILAMENT_PAGES`/`PRINTER_PAGES` plus `PrintConfigDef`
in `sidebar/settingsSearchCatalog.ts:20-58`). Visibility rule: visible rows always; invisible rows only when
the option state registry records a hidden reason (`ActionRegistry.cpp:787-796`). Clicking runs
`SettingAction::run`, calling `sidebar().jump_to_option(opt_key, type, category)` (`ActionRegistry.cpp:362-366`).
If the option's required mode is above the current mode, `run_action` first asks a modal switch question
(special wording for Developer; otherwise “Switch from X mode to Y mode”); cancel stops the run, confirm calls
`save_mode(required)` or `enable_developer_mode()` (`SpeedDialDialog.cpp:470-492`; `ActionRegistry.hpp:139-141`).
Ares' equivalent jump is `jumpToSetting` (`Sidebar::jump_to_option`, `state/warningLinks.ts:23-35`); its
settings search uses `slicer.searchSettings(catalog, query, "develop", "all")` and shows the all-modes list,
without the original's mode-switch prompt (`sidebar/SettingsSearchDialog.tsx:46-70`).

**Plugin actions.** Both plugin classes have `kind = Plugin`, so the page groups them under `Plugins` and the
run path asks `Run "<title>"?` with a `Don't ask again for this action` checkbox unless the id is in
`ask_suppressed` (`SpeedDialDialog.cpp:465-468, 500-509`; `ActionRegistry.cpp:937-951`). Script actions launch
the capability and may report `Script plugin started.` or a completion notification; page actions select the
plugin page via `plugin_pages().select_page(...)` (`ActionRegistry.cpp:147-273`). The id prefixes are
`plugin_script_action` and `plugin_page_action`; ids are never parsed back apart (`ActionRegistry.hpp:57-66`;
`speeddial.test.js:13-16`).

## 6. Storage

Original persistence is in `AppConfig` section `speed_dial` (`ActionRegistry.cpp:63-84`), with each key stored
as a JSON string:

| key | shape / order | limit / default |
| --- | --- | --- |
| `favourite_actions` | ordered array of action ids; order is the quick-launch order; deduped on read | hard cap 10 (`ActionRegistry.hpp:195`; `ActionRegistry.cpp:48-61, 724-766`); dead ids pruned and list persisted on snapshot (`:1000-1014`) |
| `stats` | object id → `{count, last}` where `last` is epoch seconds; frecency = `count * 2^(-ageDays/30)` | no stored cap; every non-Busy run increments `count` and sets `last` (`ActionRegistry.cpp:87-94, 693-721`) |
| `ask_suppressed` | array of plugin action ids with “Don't ask again” | append-only (`:937-951`) |
| `tooltip_expanded` | boolean; global footer expansion | default true when absent or non-boolean (`:953-966`) |

Recent actions are derived, not stored as a list: all actions with `last > 0`, sorted by `last` descending
(then id), truncated to `speed_dial_recent_count` (`ActionRegistry.cpp:1017-1035`). That AppConfig key defaults
to **5**, minimum 0, maximum 10 (`AppConfig.hpp:57-60`; `AppConfig.cpp:1767-1780`; Preferences spin control
`Preferences.cpp:1835-1844`). `enable_speed_dial` is seeded true when empty (`GUI_App.cpp:2870-2871`).
Favourites are returned in persisted order; actions in the snapshot are sorted by frecency desc, then title,
source, id (`ActionRegistry.cpp:982-998`). `action_json` sends id, title, full_label, source, group, kind,
input, icon, mode, desc, wiki flag, and English aliases only when different (`:444-465`).

**Where Ares keeps comparable data today.** `localStorage["ares.config"]` is a versioned record
(`state/persistence.ts:9-12, 53-103, 208-247`) holding `theme`, `mode`, `developerMode`, `preferences`,
`shortcuts`, selected presets, and other AppConfig-derived values; saved preset documents live in separate
localStorage keys `ares.processPresets` / `ares.machinePresets` / `ares.filamentPresets`
(`persistence.ts:260-267, 282-365`). Recent project files live in IndexedDB `ares-recent` stores `entries`
and `files`, newest first, max 18 (`state/recentFiles.ts:1-120`). There is **no** Speed Dial section, action
frecency, favourite action list, recent-action count, or `ask_suppressed` in Ares today (`not found` in
`web/app/src`).

## 7. Proposed implementation slices (most useful first)

The original page separates DOM-free helpers from rendering (`speeddial.js:1-4` lists the pure helpers);
those rules port 1:1 to core functions with React only rendering/dispatching. Proposed order:

| slice | contents | size (est.) | proof |
| --- | --- | --- | --- |
| 1. Action pool and snapshot | Core `speed_dial` action model: native 101-entry catalog keys/titles/groups/icons/input/mode, settings entries reusing the settings-search catalog, live plates, recent projects, plugin sources; stable ids; frecency/favourites/recents sorting and snapshot payload; wasm bridge | ~350–500 LOC core/wasm | Parity test compares all 101 native ids/titles/groups/inputs against extracted `NativeCommands`/`GUI_Factories` data; tests for frecency ordering, dead-pin pruning, recent limit 5, stable ids across rename/localization |
| 2. Pure search and page rules | Core functions mirroring `NormText`/`FuzzyRangesNorm`, `searchFields`, `fieldMatchScore`, `queryTokens`, `matchFields`, `mergeRanges`, `searchActions`, `modeFilterFromQuery`, `completionWords`, `completionFor`, `actionLabel`, `foldLabel`, `prettySource`, `actionCategory`, `actionEyebrow`, `groupActions`, `commandList`, `commandSections`, `filterTabs`, `tabTitle`, `tabAliasHint`, `shouldRenderActionList`, `selectedActionId`, `detailActionId`, `nextSel`, `visibleFavourites`, `favSlotForIndex`, `favIndexForDigit`, `favDigitFromEvent`, `revealTarget`, `spacerHeight`, `needsModeSwitch`, `modeBadge`, `actionHasWiki`, `actionHasDetail`, `detailToggleVisible`, `stateFromPayload`, `resultCountText`, `phaseClickIgnored`, `actionIcon`, `tileIcon`; wasm wrappers | ~300–450 LOC core/wasm + tests | Port every assertion in `speeddial.test.js` (duplicate labels, empty/recents, tab filter/alias, phrase-vs-token ranking, whole-word highlight, negative score, full_label alias, multi-token, mode union, English aliases, categories/groups, sections, selection/detail, fav digits, nextSel, reveal/spacer, visible favourites, mode gating, result count, hover timing, phase click grace) |
| 3. Launcher window | React launcher: 540 px centered popup, search field with ghost completion and clear, favourite bar with slots/eyebrow/context menu, grouped/windowed list, detail footer, count, empty states, resize reporting, focus handling, keyboard map, page strings | ~400–600 LOC TS/CSS | Browser tests: Space opens on Prepare/Preview; text field/control keeps Space; Escape/phase/query close behavior; search/mark/ordering; resize clamp; keyboard navigation and focus restore |
| 4. Favourites, recents, persistence | Persist `speed_dial` section in Ares config storage; pin/unpin Ctrl/Cmd+B, reorder, cap 10/full flash, Alt/Option+digit quick launch, recent count default 5 min/max 0..10, `tooltip_expanded`, `ask_suppressed`, frecency update | ~200–300 LOC | Tests ported for fav slots/full/visible favourites + browser reload test for pin order, recent count, tooltip state; storage round-trip tests |
| 5. Two-phase inputs and command dispatch | `go_to_layer` percent phase (float 0..100, preview jump), `go_to_tab` phase with live notebook pages/grace click, dispatch every existing Ares command to its existing function, settings jump, mode-switch confirmation, plugin run confirmation, wiki F1 | ~350–500 LOC | Per-action mapping tests against the table above; browser tests for layer jump, tab jump, settings jump, mode prompt cancel/confirm, plugin confirm suppression; assert missing commands remain listed with clear disabled/Info behavior |
| 6. Remaining parity polish | Hover settle/jitter/max, English alias hints/breadcrumbs, mode badges/mode keyword union, dark/light CSS variables, screen-reader labels/aria, disabled/missing commands, menu/search edge states, screenshots | ~200–300 LOC | Port hover timing tests from `speeddial.test.js:560-691`; browser screenshots for every state in §8; accessibility snapshot of roles/labels |

## 8. Pictures needed from the real window

The Lead can photograph these states from the 2.5.5 window; each row names the project/setup and key or
pointer sequence. States marked “hard” may need a stripped config/plugin setup.

| # | state | project / setup | key presses / pointer | what to capture |
| --- | --- | --- | --- | --- |
| 1 | Fresh empty-query launcher | Any simple project (e.g. one cube), no recent actions, no pins, Prepare page | Space | 540 px popup, search field placeholder, empty/initial list, no fav bar, no footer |
| 2 | Populated empty-query launcher | Project with 2–3 named plates, run several commands/actions first, pin 2–3 actions | Space | Recent section, category headers, favourite bar with slot badges, selected/eyebrow behavior |
| 3 | Typed query with matches and highlights | Same project | Space, type `layer` or `wall` | `Matching actions: N`, highlighted title/eyebrow, mode badge if present, footer description/wiki link |
| 4 | Typed query no match | Any | Space, type `zzzz` | `No actions match (Total: N)` and hidden count |
| 5 | Favourites full hint | Pin 10 actions, then pin an 11th | Space, click/press Ctrl+B on an unpinned row | Flash `Favorites are full (10 max)`, bar at 10 tiles, optimistic pin undone |
| 6 | Favourite context menu | 3+ favourites | Space, right-click a favourite tile | Move left / Move right / Unpin, disabled states at ends |
| 7 | Favourite selection eyebrow | 2+ favourites | Space, ArrowUp to fav bar, ArrowLeft/Right | Title above bar, selected outline, slot badge |
| 8 | Footer expanded vs collapsed | Action with description and/or wiki | Space, hover/select it, click chevron; F1 | Expanded description + Wiki (F1), collapsed state, wiki-only behavior, `Show details`/`Hide details` tooltip |
| 9 | Hover preview vs keyboard selection | Two actions with different descriptions | Space, ArrowDown to one, rest pointer on another | Footer describes hovered row while selection stays on keyboard row |
| 10 | Layer percentage phase | Sliced project with layers, Preview or Prepare | Space, type/select `Go to layer`, Enter, type `50`; also empty and invalid `150` | `Go to layer % (0-100)` placeholder, `Enter a layer percentage (0-100)`, `Go to 50% of the layer range`, result after Enter |
| 11 | Go to tab phase | Any project | Space, select `Go to tab...`, Enter; type `prep`; type `zzz` | `Go to tab` placeholder, `Tabs: N` / `Matching tabs: N`, `No tabs match`, tab icons/no pin, English alias hint if localized |
| 12 | Mode badge and switch confirmation | Simple mode, search an Advanced/Expert/Developer setting | Space, type setting name, Enter | Mode badge on row, switch-mode modal text and Cancel/OK behavior |
| 13 | Plugin run confirmation | Any loaded script/page plugin | Space, search/select plugin action, Enter | `Run "<name>"?`, `Don't ask again for this action`, cancel/confirm behavior |
| 14 | Dynamic plates / recents | Multi-plate project with named plates and several recent project files | Space, empty query | `Go to Plate N (name)` rows and `Open recent project` rows under their groups |
| 15 | No actions yet | Hard: empty plugin/catalog/settings pool | Space | `No actions yet` |
| 16 | No tabs | Hard: notebook with zero pages | Space, enter `Go to tab...` | `No tabs` |
| 17 | Non-English alias hit | Non-English UI, setting whose translated title differs from English | Space, type English name | English name hint + English breadcrumb highlighted beside translated eyebrow |
| 18 | Dark and light appearance | Any | Space in both themes | Popup colors, border, corner radius, hover/selection contrast |

## Ares S1 command coverage

The S1 table in `web/app/src/speedDial/catalog.ts` has 56 commands with an existing Ares function; `actions.ts` attaches each command's run function from `runs.ts`.
Commands omitted from that table (no grey rows and no "not available" messages are shown):

- **Added in S3:** `go_to_layer` (percent phase), `go_to_tab` (tab phase), and the dynamic settings,
  plate and recent-project actions. Settings rows carry their mode; an option above the current mode
  shows its badge and asks `"<title>" is a <mode> setting. Switch from <current> mode to <mode> mode to
  edit it?` before switching and jumping. Options whose mode is `develop` are omitted with developer mode.
- **Not implemented on purpose:** `toggle_developer_mode` (developer mode is not part of this work).
- **Calibration wizards (other branch):** all nine `calib_*` commands.
- **Viewport/window gaps:** `view_toggle_perspective` (Ares has one perspective camera, no projection
  toggle), `reset_window_layout` (no persisted window layout).
- **Add Text / Add SVG:** `add_primitive_text`, `add_primitive_svg` (text/SVG volume flows live on other
  branches).
- **Handy models:** all ten `add_handy_*` entries (handy model assets are not shipped in Ares).
- **Cloud/printer gaps:** `sync_ams` (Ares syncs AMS only from a Devices page printer row with its printer
  id), `preset_bundle` (preset bundle dialog not available), `sync_presets` (browser has no cloud preset
  sync).
- **Export gaps:** `export_drc_single`, `export_drc_multi` (DRC export unavailable), `export_config`
  (preset bundle export unavailable).
- **Help/browser gaps:** `help_open_config_folder` (no configuration folder in the browser),
  `help_migrate_filament_presets` (no legacy preset migration), `help_troubleshoot` (no troubleshoot UI),
  `help_network_test` (no network test dialog), `help_benchmark_3d_scene` (no benchmark), `help_tip_of_the_day`
  (no tips), `help_check_updates` (no update check), `open_wiki`, `open_youtube` (external links not wired).
- **Plugins:** `open_plugins`, `refresh_plugins`, `install_plugin`, `install_local_plugin` and all plugin
  script/page actions (no plugin runtime in the browser).

## Ares S2 storage

`ares.config.speedDial` holds the page state: `enabled` (default true), `recentCount` (default 5, 0..10),
`favourites` (ordered ids, max 10), `stats` (`{count, last}` epoch seconds; frecency halves every 30 idle
days) and `tooltipExpanded` (default true). The Preferences rows for W42 are "Open the Speed Dial from the
keyboard" (checkbox, description "When enabled, the Speed Dial keyboard shortcut (Space by default) opens
the action search from any page.") and "Recent actions" (number 0..10, unit "actions", description "How
many recently launched actions to show at the top of the Speed Dial. Set to 0 to hide recent actions.").
