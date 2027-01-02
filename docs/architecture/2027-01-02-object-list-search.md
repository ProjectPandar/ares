# Object list search (TODO 867)

No code. Picture of the original with hits (`plater-selection/multi-selection.3mf`, query `i`):
`~/ares-evidence/w36/todo668/w12-867probe/screenshots/hits.png`.

## Original (2.5.5)

| Topic | Source | Behaviour |
|---|---|---|
| Field and colours | `Plater.cpp:3584-3639` | `StaticBox` `m_search_bar`, radius 0, border `#CECECE`; `TextInput` with `search` SVG (16 px), hint **"Search plate, object and part."**, text `#262E30`, `Label::Body_13`, 16 px high. Focus sets border `#009688`, positions `SearchObjectDialog` under the field, and enables the field (disabled on GTK while the popup is open). |
| Shown with list | `Plater.cpp:3626-3630, 6909-6920` | Search bar and list are hidden together; `Sidebar::show_object_list(show)` shows/hides both. Exit-search sets border `#CECECE` and clears the field. |
| Ctrl+F | `MainFrame.cpp:938-941`; `Plater.cpp:1205-1210`; shortcut `Search = Ctrl+F` | On Prepare or Preview, `Shortcut::Search` calls `Sidebar::can_search()`, which only focuses the field when `m_search_bar->IsShown()`. On Preview the object list/search bar is hidden, so Ctrl+F does nothing. |
| Popup | `Search.cpp:753-957` (`SearchObjectDialog`) | A borderless `PopupWindow` under the field with a white scrollable list. Opening it (`Popup`) clears the field, refreshes the name list with `assembly_plate_object_name()`, calls `search_object("")` and shows every node. A text event calls `assembly_plate_object_name()` + `search_object(text)` + `update_list()`. |
| What is searched | `ObjectDataViewModel.cpp:1570-1598` (`assembly_plate_object_name`, `assembly_name`) | Flat tree walk from every plate: plate row name is the plate name; every other row's search string is `parent path + ":" + node name` (objects, parts, instances, layers/settings rows — every child node the model exposes). Tip/tooltip is the same path. No settings values or option labels. |
| Matching | `ObjectDataViewModel.cpp:1606-1637` (`search_object`) | Case-insensitive **substring** (`MakeLower().find`), not fuzzy. Every occurrence is wrapped in `<b>…</b>` in the hit's displayed name. Results stay in tree-walk order (no score, no sort). Empty query returns the complete flat list. |
| Marked text, icon, second line | `Search.cpp:330-445` (`SearchItem::OnPaint`) | Text is drawn character by character: inside `<b>` uses `Label::Head_14` (bold), outside `Label::Body_14`; colour `#323A3C`. No icon is drawn for object hits (the icon table in `SearchListModel` is used by the settings dialog, not this popup). The second line (`m_availability`) is empty for object hits; the tooltip is the path. |
| Empty query / no hit | `ObjectDataViewModel.cpp:1608-1610`; `Search.cpp:897-957` | Empty field -> all rows in flat path form. No match -> `get_found_list()` empty, popup shows an empty white scrolled panel (no text message). |
| Keys | `Search.cpp:785-790, 897-915` | Typing updates hits. Escape (`close_on_escape`) calls `Die()`: returns focus to the object list, dismisses popup, clears the field and exits search. No arrow/Enter navigation in `SearchObjectDialog`; items are mouse-only (Enter has no handler). |
| Focus loss | `Search.cpp:854-895` | `Dismiss`/`MSWDismissUnfocusedPopup`: on Wayland checks focus left popup/field; elsewhere mouse position outside field and popup rect calls `Die()` (same clear + focus return). Clicking outside therefore closes/clears. |
| Click on a hit | `Search.cpp:476-483`; `Plater.cpp:1196-1203, 21635`; `GUI_ObjectList.cpp:1072-1081` | Left down highlights with `#BFE1DE`; left up calls `SearchObjectDialog::Die()` then posts `wxCUSTOMEVT_JUMP_TO_OBJECT` with the node. `Plater::jump_to_object` -> `ObjectList::selected_object(node)`: focuses list, selects that row, scrolls it into view (`ensure_current_item_visible`), `selection_changed()` updates canvas/plate selection (the item's plate becomes active via the selected object), and selected row stays selected; search is cleared. |
| Preview / assembly | `MainFrame.cpp:938-941`; `Plater.cpp:1205-1210`; `Search.cpp:847-849, 904` | Preview: search bar hidden -> Ctrl+F no-op. Assembly view: `assembly_plate_object_name()` is called before every search so assembly plate names participate in search; clicking a hit jumps through the same ObjectList selection. |

## Ares today and dependency of Ctrl+F

Ares has the object list but **no search field, popup, match markup or jump**; today Ctrl+F is owned by
the settings search: `SettingsSearchDialog.tsx` (opened by the sidebar **"Search settings"** button
`Sidebar.tsx:78-82` and by Ctrl+F), `shortcutTable.ts:915-925` `Search` Ctrl+F, `browserKeys.ts`
Ctrl+F, `web/e2e/settingsSearch.spec.ts` (marked results/keys/Preview guard), `flushOptionRecalculation.spec.ts`
and `flushRecalculation.spec.ts` (use Ctrl+F to open settings search), and `docs/architecture/web-settings-search.md`
(row 26 defers object search). `SpeedDial` exists in the shortcut table but is not wired in the browser
(`web-shortcuts.md:76`, `web-preferences.md` / `preferences-rows.md`).

**Decision checked against source:** Ctrl+F goes to the object-list search field as in the original
(`MainFrame.cpp:938-941` -> `can_search` -> search bar), not to the settings search. The settings
search keeps its **"Search settings"** button (`Sidebar.tsx`) and its own dialog, now with no Ctrl+F
binding; its existing Ctrl+F tests/docs must be updated with any future code order. Object-list search
is hidden with the list and is a no-op on Preview (and in the assembly view only if the list/search bar
is shown); it never steals Ctrl+F in Preview.

**Missing in Ares:** search bar + icon/hint/colours, Ctrl+F route to it, flat assembly path index,
case-insensitive substring match with `<b>`-style marked text, popup list, mouse hit jump (plate,
scrolling, canvas selection), Escape/outside-clear/focus-return, Preview/assembly guards.
