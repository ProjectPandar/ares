# Daily tips / Show Tip of the Day (OrcaSlicer 2.5.5)

## a. Choice of a tip

| Item | Source | Behaviour |
|---|---|---|
| Database read | `HintNotification.cpp:334-500` | `resources/data/hints.ini`; each `[hint:Name]` yields text, weight, tags, hypertext, link, image |
| Order and weights | `HintNotification.cpp:338-348, 538-587`; `HintNotification.hpp:78-81` | all weights equal in 2.5.5; `get_next_hint_id()`/`get_prev_hint_id()` wrap around the loaded list (`:538-545`); `get_random_next()` chooses among not-displayed eligible hints and marks the chosen one |
| Tags | `HintNotification.cpp:220-310, 437-441` | tag logic exists but 0 tips use `enabled_tags` or `disabled_tags` (`grep -v '^#' hints.ini`) |
| Tag data in 2.5.5 | `resources/data/hints.ini` | none: 0 `enabled_tags`, 0 `disabled_tags`, 0 `weight`, 0 `image`, 0 `hypertext_type` (comment lines excluded) |
| "Already displayed" | `HintNotification.cpp:64-119, 377-435, 548-587`; `DailyTips.cpp:348-363` | used IDs are saved in `user/hints.cereal`; when every eligible hint was shown, `clear_used()` resets `was_displayed` so the set starts again |
| Previous / Next | `HintNotification.cpp:524-545`; `DailyTips.cpp:348-363`; `NotificationManager.cpp:2887` | Previous/Next wrap around the loaded list (`get_prev_hint_id`/`get_next_hint_id`); a new start asks for a random not-shown hint |

## b. The three places

| Place | Appears / disappears | Texts, buttons, size | Links |
|---|---|---|---|
| Help → Show Tip of the Day | Opens an in-canvas panel/window; closed by its close button or another view (`MainFrame.cpp:2947`; `GLCanvas3D.cpp:1823`; `DailyTips.cpp:574-651`) | Hint title/text, Previous, Next, “For more information, please check out our Wiki” link (5 tips), image in the horizontal/vertical layout; fixed panel size from the renderer (`DailyTips.cpp:104-138, 255-346`) | Text hyperlink runs `hypertext_link`/settings/preferences action (`HintNotification.cpp:455-475`); Wiki link launches the browser with `documentation_link` (`DailyTips.cpp:96-102`) |
| Panel below the progress bar while slicing | With the slicing progress notification (`SlicingProgressNotification.cpp:285-345, 400 ff.`); folded or expanded, `show_hints` remembers the fold | Title and tip text, previous/next arrows, expand/collapse; panel width follows the notification | Same Wiki documentation link |
| "Did you know" after start | Only when `show_hints == "true"` at startup (`GUI_App.cpp:1111-1114`; `NotificationManager.cpp:3058-3080`); default false (`AppConfig.cpp:388`) | Hint notification with text, Previous/Next and close | Same Wiki documentation link |

## c. The 37 tips

Only two columns in 2.5.5: no hypertext types, no tags, no weights, no images; 5 tips have a documentation link.

| Tip | Documentation link |
|---|---|
| hint:Precise wall | yes |
| hint:Sandwich mode | no |
| hint:Chamber temperature | yes |
| hint:Calibration | yes |
| hint:Auxiliary fan | yes |
| hint:Air filtration | yes |
| hint:G-code window | no |
| hint:Switch workspaces | no |
| hint:How to use keyboard shortcuts | no |
| hint:Reverse on even | no |
| hint:Cut Tool | no |
| hint:Fix Model | no |
| hint:Timelapse | no |
| hint:Auto-Arrange | no |
| hint:Auto-Orient | no |
| hint:Lay on Face | no |
| hint:Object List | no |
| hint:Search Functionality | no |
| hint:Simplify Model | no |
| hint:Slicing Parameter Table | no |
| hint:Split to Objects/Parts | no |
| hint:Subtract a Part | no |
| hint:STEP | no |
| hint:Z seam location | no |
| hint:Fine-tuning for flow rate | no |
| hint:Split your prints into plates | no |
| hint:Speed up your print with Adaptive Layer Height | no |
| hint:Support painting | no |
| hint:Different types of supports | no |
| hint:Printing Silk Filament | no |
| hint:Brim for better adhesion | no |
| hint:Set parameters for multiple objects | no |
| hint:Stack objects | no |
| hint:Flush into support/objects/infill | no |
| hint:Improve strength | no |
| hint:When do you need to print with the printer door opened | no |
| hint:Avoid warping | no |

## d. Where it goes in Ares

| Piece | Ares destination | Notes |
|---|---|---|
| Hint data and chooser | `web/app/src/state/dailyTips.ts` (new) | Parse the same `[hint:...]` entries; random not-shown sequence, previous/next wrap; no tags/weights needed |
| Help → Show Tip of the Day | `web/app/src/shell/HelpMenu.tsx` / `HelpMenu` owner, panel in `web/app/src/preview/` or `viewport/` | Same rendered tip, Previous/Next, Open Documentation, hypertext actions |
| Slicing progress panel | `web/app/src/notifications/` progress/job source + `shell/StatusBar.tsx` | Fold state in `preferences.ts` as `showHints` / stored `show_hints`; visible only while slicing |
| “Did you know” after start | `web/app/src/notifications/sources.tsx`; preference default false | Only when stored `show_hints` is true |
| `hints.ini` resource | `web/app` build data import | Other `OrcaSlicer/resources` files are copied by `web/scripts`/build from `OrcaSlicer/resources`; add `resources/data` to the sparse checkout inputs and import/bundle `data/hints.ini` like the existing resources |

Open points for step 2: Ares has no daily-tip host yet, no `show_hints` preference key, and `hints.ini` is not yet copied into the web bundle; 37 tips, 5 documentation links, no hypertext links, no tags, no weights, no pictures.
