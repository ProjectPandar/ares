# Plate picture states while slicing (TODO 848)

Source of truth: OrcaSlicer 2.5.5 (`GLCanvas3D.cpp`, `IMToolbar.hpp`, `MainFrame.cpp`, `PartPlate.cpp`). Ares today: `web/app/src/preview/PlateStrip.tsx`, `web/app/src/state/allPlatesState.ts`, `web/app/src/state/actions.ts`, `web/app/src/shell/TopBar.tsx`, `web/app/src/sidebar/ObjectList.tsx`, `web/app/src/styles/preview.css`.

## Pictures

Original 2.5.5, `two-plates.3mf` with a slowed copy (layer height 0.02, 2x mesh) while **Slice all** runs, plate 1 done and plate 2 at 5%:

![Original while slicing](2027-01-01-plate-slice-states/original-slicing.png)

Ares in the same state (plate 1 done, plate 2 slicing):

![Ares while slicing](2027-01-01-plate-slice-states/ares-slicing.png)

Original 2.5.5, plate 2 has an object over the bed boundary, **Slice all** has failed on plate 2:

![Original failed plate](2027-01-01-plate-slice-states/original-failed.png)

Ares in the same state:

![Ares failed plate](2027-01-01-plate-slice-states/ares-failed.png)

## Rule table

| # | Source line | Original 2.5.5 (state, colour/size/text constants) | Ares today (file:line) | Status |
|---|---|---|---|---|
| 1 | `GLCanvas3D.cpp:10575-10579` | Plate toolbar is drawn only in Preview (`m_render_preview` set when the toolbar is disabled). | `PlateStrip.tsx:11-27` is mounted on the Preview page. | same |
| 2 | `GLCanvas3D.cpp:7822-7831`, `10623` | All Plates item exists only when more than one non-empty plate (`show_stats_item`). | `allPlatesState.ts:20-23` `showItem = total > 1`; `PlateStrip.tsx:28`. | same |
| 3 | `GLCanvas3D.cpp:10624-10661` | Item state: all ready → SLICED; any failed → SLICE_FAILED and item unselected; 0 ready → UNSLICED; partial → SLICING. | `allPlatesState.ts:24-36` same transitions; `active = selected && showItem && !failed` at `:38`. | same |
| 4 | `GLCanvas3D.cpp:10817-10819`, `10827-10833` | Top/bottom text: `Slicing: N` / `Slice all` with `k / n`; failed `Failed` / `k / n`; sliced `All Plates` / `Stats`. | `PlateStrip.tsx:20-25` same strings. | same |
| 5 | `GLCanvas3D.cpp:10804`, `10823-10829` | Stats bar: 5 px (`5.0f * f_scale`) background `IM_COL32(128,128,128,255)`, progress `IM_COL32(0,150,136,255)`; failed `IM_COL32(225,74,74,255)`; item background `plate_bg` (`255,255,255,10` dark / `0,0,0,10` light). | `PlateStrip.tsx:29-40` text-only button; `preview.css:367-390` border/background `var(--panel)`, no bar. | missing |
| 6 | `GLCanvas3D.cpp:7813-7818`, `10746-10772`, `10806` | Stats item images `im_all_plates_{stats,idle,slicing,failed}` (SVG loaded at 200 px), 100 px icon (`10675`), selected/hover border `COL_ORCA` / `COL_ORCA_HOVER`. | No icon or image; text-only `plate-stats` button (`PlateStrip.tsx:29-40`). | missing |
| 7 | `GLCanvas3D.cpp:10780-10791` | Stats click: if not FAILED and process not running, select stats item and post `EVT_GLTOOLBAR_SLICE_ALL`; failed state click ignored. | `actions.ts:296-309`: returns while slicing or failed, sets `allPlatesStats` and calls `sliceAllPlates()`; `PlateStrip.tsx:35` disables button while slicing/failed. | different |
| 8 | `GLCanvas3D.cpp:10594-10618` | Per-plate state machine uses `IMToolbarItem::SliceState` UNSLICED/SLICING/SLICED/SLICE_FAILED; `get_slicing_percent() < 0` → UNSLICED, else SLICING. | `PlateStrip.tsx:42-57` only tests `index in plateSlices`; no per-plate state or percent. | missing |
| 9 | `GLCanvas3D.cpp:10598-10613`, `PartPlate.hpp:670-690` | SLICED = valid result and ready for print; SLICE_FAILED = valid but not ready, or non-empty and not sliceable, or broken mixed filament. | `allPlatesState.ts:24-29` checks `gcodeCheckResult` only for the stats item; `PlateStrip.tsx:43` marks a plate sliced as soon as `plateSlices[index]` exists. | different |
| 10 | `GLCanvas3D.cpp:10941-10943` | Empty plate: fill `plate_dim`, no badge. | `PlateStrip.tsx:55` shows `Not sliced` for every plate without `plateSlices`, including empty ones. | different |
| 11 | `GLCanvas3D.cpp:10944-10950` | UNSLICED non-empty: `plate_dim` fill (`30,30,30,100` dark / `0,0,0,50` light), bottom-right pill `Slice` with `orca_active`/`orca_hover` background and white (dark: 0.9) text, 15 px font. | `preview.css:55-63` bottom strip `Not sliced`, background `#000000a0`, text `#e6e6e6`, 11 px; no dim fill and no `Slice` pill (`PlateStrip.tsx:55`). | different |
| 12 | `GLCanvas3D.cpp:10951-10964` | SLICING: fill `plate_bg`, then bottom-up dim rect height `button_height * percent / 100` with `plate_dim`, bottom-right pill `int(percent)%` on `window_bg`, 15 px. | No slicing fill or percentage; `PlateStrip.tsx:55` still says `Not sliced` while slicing. | missing |
| 13 | `GLCanvas3D.cpp:10965-10976` | SLICE_FAILED: red tint `IM_COL32(64,1,1,64)`, red circle radius `14*f_scale` `IM_COL32(225,74,74,255)`, exclamation mark `60,44,48` dark / `202,186,186` light, bottom-right `Review` pill `225,74,74` (hover `239,88,88`). | No failed overlay/badge in `PlateStrip.tsx`; only `Failed k / n` in stats item (`PlateStrip.tsx:23-24`). | missing |
| 14 | `GLCanvas3D.cpp:10977-10978` | SLICED: fill `plate_bg`. | No overlay; `PlateStrip.tsx:42-57` only hides `Not sliced`. | missing |
| 15 | `GLCanvas3D.cpp:10981-10983` | Plate number: 18 px (`18.0f * f_scale`), top-left offset `4,2` px, colour dark `.9` / light `.3`. | `preview.css:47-54`: `#fff`, 600 weight, top 3 left 6, 1 px black shadow; `PlateStrip.tsx:54`. | different |
| 16 | `GLCanvas3D.cpp:10675-10676`, `10726-10729` | Icon 100x100 (`100*f_scale`), frame padding `1*f_scale`, margin `4*f_scale`, border `2*f_scale`, item spacing `4*f_scale`, window padding `8*f_scale`. | `preview.css:7,21-29`: `--plate-thumb-size: 96px`, border 2 px, padding 0, gap 8 px (`:9-20`). | different |
| 17 | `GLCanvas3D.cpp:10707-10713`, `10726-10729` | Window background dark `.13,.13,.15,.5` / light `1,1,1,.7`; hover `plate_toolbar_hover_color` (`.67,.67,.67`, alpha `.6` dark / `1` light); selected border `COL_ORCA` / `COL_ORCA_HOVER`. | `preview.css:9-19,39-46`: `color-mix(in srgb, var(--panel) 70%, transparent)`, radius 6, top/left 10, hover `var(--border-strong)`, current `var(--accent)`. | different |
| 18 | `GLCanvas3D.cpp:10884-10906` | Click a failed non-empty plate: switch to 3D/Prepare, select plate, `zoom_to_bed()`, reset gizmos, reload scene, `select_tab(TAB_ID_PREPARE)`. | `PlateStrip.tsx:51` always `selectPlate(index)`; stays on Preview and never resets gizmos/zooms. | missing |
| 19 | `GLCanvas3D.cpp:10907-10918` | Click any other plate: only while process not running; selects plate, posts `EVT_GLTOOLBAR_SELECT_SLICED_PLATE`; zoom skipped when active and unsliced. | `PlateStrip.tsx:51` calls `selectPlate(index)` unconditionally, including during slicing; `actions.ts:279-283` slices only via explicit buttons. | different |
| 20 | `MainFrame.cpp:2319`, `2467-2488` | Slice button default label `Slice plate`; popup offers `Slice all` / `Slice plate`; choosing changes label and `m_slice_select`. | `TopBar.tsx:266-284`: SplitAction label `Slicing`, options `Slice plate` / `Slice all`, default `Slice plate`; `SplitAction.tsx:10-28`. | same |
| 21 | `MainFrame.cpp:2528-2574` | `get_enable_slice_status`: false while slicing, gcode/exported mode, broken mixed filament; `eSliceAll` always true otherwise; `eSlicePlate` false if current plate valid or not sliceable. | `TopBar.tsx:215-217`: `sliceDisabled` includes `!scene`, slicing, `printerSelectionPending`, engine not ready, blocker; `slicePlateDisabled` adds current live validation error, but does not disable when current slice result is valid. | different |
| 22 | `MainFrame.cpp:2473-2474`, `SplitAction.tsx:59` | Slice button label remains `Slice all` / `Slice plate` while disabled during slicing (SideButton disabled, no busy text). | `TopBar.tsx:270` passes `busy={slicing}`; `SplitAction.tsx:59` shows `Slicing…`; single-plate button also shows `Slicing…` (`TopBar.tsx:293`). | different |
| 23 | `MainFrame.cpp:2579-2603`, `2635-2643` | `get_enable_print_status`: Export G-code / Print plate require current plate `is_slice_result_valid()` / `is_slice_result_ready_for_print()` and `!is_all_plates_selected()`. | `TopBar.tsx:218-228`: Export disabled when `slice.status !== "done"`; Print disabled when not done or `!sliceReadyForPrint(slice.gcodeCheckResult)`; no all-plates-selected guard. | different |
| 24 | `MainFrame.cpp:2644-2652` | Export all requires all plates `is_slice_result_ready_for_export()` (ready for print and printable instances). | `TopBar.tsx:230-235`: `Export all` disabled only when slicing or no plate slice exists. | different |
| 25 | `PartPlate.cpp:2586-2755` | `render_icons` draws delete/orient/arrange/lock/filament-map/name/move-front/IMEX/plate-settings/number icons; no slice-state branch, nothing greyed during slicing; plate thumbnail dimming is in `GLCanvas3D.cpp`. | `sidebar/ObjectList.tsx:298-340` draws Arrange/Lock/Customize buttons with no slice-state check; no greyed state during slicing. | same |
| 26 | `GLCanvas3D.cpp:10986-10992`, `PartPlate.cpp:5483-5499` | Failed plate keeps its 3D plate scene and model visible in Preview; clicking its thumbnail returns to Prepare. | `PlateStrip.tsx:51` selects plate only; Ares Preview canvas is empty/grey for the failed plate and errors appear as toasts (`ares-failed.png`). | different |

Counts: **8 same, 11 different, 7 missing**.

## Repair list, smallest first

1. Show per-plate UNSLICED `Slice` pill and dim fill, and hide `Not sliced` on empty plates (`PlateStrip.tsx:42-57`, `preview.css:55-63`).
2. Add the per-plate SLICING percentage fill and `%` pill using `slice.progress` (`PlateStrip.tsx:11-57`; `actions.ts:362-380`).
3. Add the SLICE_FAILED red tint, exclamation mark and `Review` pill from `plateErrors` (`PlateStrip.tsx:42-57`, `preview.css`).
4. Add the stats item progress/red bar (`5px`, `128,128,128` / `0,150,136` / `225,74,74`) and the four state icons (`PlateStrip.tsx:29-40`).
5. Make a failed plate click return to Prepare and select/zoom the plate (`PlateStrip.tsx:51`, `actions.ts`).
6. Disable plate clicks while slicing and make `Slice plate` disabled when the current plate has a valid slice result (`PlateStrip.tsx:45`, `TopBar.tsx:215-217`).
7. Align Slice/Export/Print/Export all enable rules with `MainFrame.cpp:2528-2660` (current plate validity, all-plates selection, all-ready export).
8. Remove the `Slicing…` busy label from the Slice split button, or change both labels to match the original (`TopBar.tsx:270`, `SplitAction.tsx:59`).
9. Match toolbar sizing/colour constants: 100 px icons, 4 px margins, 8 px padding, window/hover/selected colours, 18 px plate number (`preview.css:7-63,367-390`).
10. Restore the failed plate's 3D view in Preview instead of an empty canvas (`PlateStrip.tsx`, `preview/`).

## Page part (implemented)

- `.state/plateSliceState.ts` (`plateSliceState`) decides one plate's state from `plate.instances`, `plateErrors`, `plateSlices`, `slice` and `currentPlate`: `empty`, `unsliced`, `slicing { percent }`, `sliced`, `failed` (`GLCanvas3D.cpp:10594-10618`, `IMToolbar.hpp:18-23`).
- `preview/PlateStrip.tsx` draws only that state: `data-plate-state`, `data-plate-percent`, the `Slice` / `NN%` / `Review` pill, failed red tint/exclamation mark, `aria-description` from `plateStateText` (one switch), stats item icon/bar from `state/allPlatesState.ts`. `state/sliceRules.ts` is the single rule function for Slice plate / Slice all / Export G-code / Print plate / Export all, from `MainFrame.cpp:2528-2660` and `PartPlate.cpp:8293-8336`.
- Lock while slicing comes from `slice.status === "slicing"` in `PlateStrip.tsx` (`disabled` on the stats and non-failed plate buttons) and from `sliceRules.ts` in `TopBar.tsx`; the failed plate remains clickable and its click selects the plate and navigates to Prepare (`PlateStrip.tsx`).
- `web/e2e/plateSliceStates.spec.ts` proves: unsliced → sliced through Slice all; buttons locked while a slice request is held with `replyHold.ts`; failed plate click returns to Prepare with plate 2 selected (`tests/parity/plate-slice-states/one-fails.3mf`).
