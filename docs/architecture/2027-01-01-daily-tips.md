# Daily tips / Show Tip of the Day (OrcaSlicer 2.5.5)

## a. Choice of a tip

| Item | Source | Behaviour |
|---|---|---|
| Database read | `HintNotification.cpp:334-500` | `resources/data/hints.ini`; each `[hint:Name]` yields text, weight, tags, hypertext, link, image |
| Order and weights | `HintNotification.cpp:338-348, 382-435`; `HintNotification.hpp:78-81` | weighted random order, `get_random_next()` avoids repeating the shown hint; recursion counter -1 retrieves the same hint |
| Tags | `HintNotification.cpp:220-310, 437-441` | `enabled_tags`: every tag must match; `disabled_tags`: any match rejects the hint |
| Tag data in 2.5.5 | `resources/data/hints.ini` | only 2 tips use `enabled_tags`, 1 uses `disabled_tags`; no other tag vocabulary is defined by the file |
| "Already displayed" | `HintNotification.cpp:377-435`; `DailyTips.cpp:348-363` | `was_displayed` is kept with the loaded hint data; shown hints are marked and skipped by the random chooser |
| Previous / Next | `DailyTips.cpp:348-363, 459-520`; `NotificationManager.cpp:2887` | Previous/Next ask the database for the neighbouring hint; a new start asks for a random hint |

## b. The three places

| Place | Appears / disappears | Texts, buttons, size | Links |
|---|---|---|---|
| Help → Show Tip of the Day | Opens an in-canvas panel/window; closed by its close button or another view (`MainFrame.cpp:2947`; `GLCanvas3D.cpp:1823`; `DailyTips.cpp:574-651`) | Hint title/text, Previous, Next, Open Documentation, image in the horizontal/vertical layout; fixed panel size from the renderer (`DailyTips.cpp:104-138, 255-346`) | Text hyperlink runs `hypertext_link`/settings/preferences action (`HintNotification.cpp:455-475`); Open Documentation launches the browser with `documentation_link` (`DailyTips.cpp:96-102`) |
| Panel below the progress bar while slicing | With the slicing progress notification (`SlicingProgressNotification.cpp:285-345, 400 ff.`); folded or expanded, `show_hints` remembers the fold | Title and tip text, previous/next arrows, expand/collapse; panel width follows the notification | Same hypertext action and Open Documentation link |
| "Did you know" after start | Only when `show_hints == "true"` at startup (`GUI_App.cpp:1111-1114`; `NotificationManager.cpp:3058-3080`); default false (`AppConfig.cpp:388`) | Hint notification with text, Previous/Next and close | Same hypertext/documentation actions |

## c. The 37 tips

| Tip | Documentation link | hypertext_type | Image |
|---|---|---|---|
| hint:Precise wall | yes | none | no |
| hint:Sandwich mode | no | none | no |
| hint:Chamber temperature | yes | none | no |
| hint:Calibration | yes | none | no |
| hint:Auxiliary fan | yes | none | no |
| hint:Air filtration | yes | none | no |
| hint:G-code window | no | none | no |
| hint:Switch workspaces | no | none | no |
| hint:How to use keyboard shortcuts | no | none | no |
| hint:Reverse on even | no | none | no |
| hint:Cut Tool | no | none | no |
| hint:Fix Model | no | none | no |
| hint:Timelapse | no | none | no |
| hint:Auto-Arrange | no | none | no |
| hint:Auto-Orient | no | none | no |
| hint:Lay on Face | no | none | no |
| hint:Object List | no | none | no |
| hint:Search Functionality | no | none | no |
| hint:Simplify Model | no | none | no |
| hint:Slicing Parameter Table | no | none | no |
| hint:Split to Objects/Parts | no | none | no |
| hint:Subtract a Part | no | none | no |
| hint:STEP | no | none | no |
| hint:Z seam location | no | none | no |
| hint:Fine-tuning for flow rate | no | none | no |
| hint:Split your prints into plates | no | none | no |
| hint:Speed up your print with Adaptive Layer Height | no | none | no |
| hint:Support painting | no | none | no |
| hint:Different types of supports | no | none | no |
| hint:Printing Silk Filament | no | none | no |
| hint:Brim for better adhesion | no | none | no |
| hint:Set parameters for multiple objects | no | none | no |
| hint:Stack objects | no | none | no |
| hint:Flush into support/objects/infill | no | none | no |
| hint:Improve strength | no | none | no |
| hint:When do you need to print with the printer door opened | no | none | no |
| hint:Avoid warping | no | none | no |

## d. Where it goes in Ares

| Piece | Ares destination | Notes |
|---|---|---|
| Hint data and chooser | `web/app/src/state/dailyTips.ts` (new) | Parse the same `[hint:...]` entries; weighted random, previous/next, tags only if the data uses them (2 enabled / 1 disabled) |
| Help → Show Tip of the Day | `web/app/src/shell/HelpMenu.tsx` / `HelpMenu` owner, panel in `web/app/src/preview/` or `viewport/` | Same rendered tip, Previous/Next, Open Documentation, hypertext actions |
| Slicing progress panel | `web/app/src/notifications/` progress/job source + `shell/StatusBar.tsx` | Fold state in `preferences.ts` as `showHints` / stored `show_hints`; visible only while slicing |
| “Did you know” after start | `web/app/src/notifications/sources.tsx`; preference default false | Only when stored `show_hints` is true |
| Hypertext actions | `state/settingsSearch.ts`, settings/gizmo navigation, `state/preferenceActions.ts` | `settings` opens the settings search/option, `preferences` opens Preferences; `link` opens browser |
| `hints.ini` resource | `web/app` build data import | Other `OrcaSlicer/resources` files are copied by `web/scripts`/build from `OrcaSlicer/resources`; add `resources/data` to the sparse checkout inputs and import/bundle `data/hints.ini` like the existing resources |

Open points for step 2: Ares has no daily-tip host yet, no `show_hints` preference key, and `hints.ini` is not yet copied into the web bundle; the 37 tips have 6 hypertext types (`settings`, `preferences`, `link`; `grep -c hypertext_type` = 6), 5 documentation links and no pictures.
