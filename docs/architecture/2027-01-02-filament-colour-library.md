# Filament colour library (OrcaSlicer 2.5.5) — TODO 862 survey

Branch `w37/todo862-filament-colour-library-0102`, from the merged `w37/todo823-coloured-import-0101` tip after W36 batch 10e (`2ab42f3a42`, followed by the cut-section clippy fix) at `1f7255e864`. Original citations are OrcaSlicer v2.5.5 (`3c88cf761e`) under `OrcaSlicer/`. This step changes documentation only; no code or resources are added.

## Source boundary

- `OrcaSlicer/src/slic3r/GUI/FilamentPickerDialog.{hpp,cpp}` (856 lines of `.cpp`): the official
  filament picker window.
- `OrcaSlicer/src/slic3r/GUI/EncodedFilament.{hpp,cpp}`: reads the colour-code JSON, orders and
  keys `FilamentColor` values, translates Orca filament ids to Bambu ids, and resolves names.
- `OrcaSlicer/src/slic3r/GUI/FilamentBitmapUtils.{hpp,cpp}`: `create_filament_bitmap`
  (`:456-471`) and the single/dual/triple/quadruple/gradient swatches (`:349-470`); the rounded
  `draw_rounded_filament_swatch` (`:155-191`) is for the mixed-filament UI, not this window.
- `OrcaSlicer/src/slic3r/GUI/PresetComboBoxes.cpp`: the swatch button handler (`:913-981`), the
  current value reader (`get_cur_color_info`, `:1587-1616`), the plain picker fallback
  (`show_default_color_picker`, `:1618-1627`), and the write (`sync_colour_config`, `:1629-1663`).
- `OrcaSlicer/src/slic3r/GUI/Plater.cpp`: `on_filament_color_changed` (`:14124-14141`) and event
  definition (`:350`).
- `OrcaSlicer/src/libslic3r/Preset.cpp`: the `" (modified)"` suffix (`:515-531`, `:878`).
- `OrcaSlicer/src/libslic3r/Print.cpp:273-330`, `GCode.cpp:8396-8410`, `PresetBundle.cpp:4465-4510`:
  the slice invalidation, G-code config block and app-config export.

Existing Ares documentation to update when the port lands:
`docs/architecture/web-slot-colour-picker.md` (its "Deferred" section already names this dialog).

## 1. When the official picker opens instead of the plain picker

The filament row is `PlaterPresetComboBox`; only physical filament slots have the 20 px colour
button `clr_picker` (`PresetComboBoxes.cpp:913-923`). Mixed slots are separate rows and do not use
this picker (`update_mixed_filament_list`).

On a press (`:923-980`):

1. `fila_type = Preset::remove_suffix_modified(GetValue().ToUTF8().data())` (`:925`).
   `GetValue()` is the combo's selected preset label; `remove_suffix_modified` strips a leading
   `" (modified)"` if present (`Preset.cpp:527-531`). Note the helper checks
   `starts_with`, not `ends_with`.
2. `is_official = boost::algorithm::starts_with(fila_type, "Bambu")` (`:926`). Only this branch
   opens `FilamentPickerDialog`; every other preset opens the plain `ColorPickerDialog`
   (`show_default_color_picker()`, `:974-975`). A project/local preset named `"Bambu ..."` is
   therefore treated as official.
3. The preset row is looked up in `m_preset_bundle->filament_presets[m_filament_idx]` and
   `m_collection->find_preset(name)` (`:930-932`). The id passed to the dialog starts as the
   literal `"GFA00"`; when the preset exists it is
   `agent->from_orca_filament_id(selected_preset->filament_id)` when a network agent is live, else
   `selected_preset->filament_id` (`:933-937`). `FilamentPickerDialog` and
   `FilamentColorCodeQuery` also translate an Orca id to its Bambu id when the map lookup misses
   (`EncodedFilament.cpp:55-64`), using `BBLPrinterAgent::bambu_filament_id`
   (`resources/printers/bambu_filament_ids.json`). The literal fallback `"GFA00"` is a Bambu id
   (PLA Basic).
4. The initial colour is `get_cur_color_info()` (`:937`, `:1587-1616`). It reads the plater's
   render colour strings (`get_filament_colors_render_info`, i.e. the slot's multi-colour list split
   by spaces) and `get_filament_color_render_type` (`:1589-1603`). It parses each non-empty
   `wxColour` into a `std::set<wxColour, wxColorSorter>`, then calls `EndSet(type == "0" ? 0 : 1)`
   (`:1605-1615`). `EndSet` forces `SINGLE_CLR` when fewer than two valid colours survive;
   otherwise type `"0"` is `GRADIENT_CLR` and anything else is `MULTI_CLR`
   (`EncodedFilament.hpp:102-119`). Invalid colour strings are skipped; an empty result remains
   `SINGLE_CLR` with no colours.
5. The dialog receives `(fila_id, fila_color, fila_type, filament_color_picker_value(project_config,
   m_filament_idx))` (`:940-941`). The last argument is the ordered picker value: primary from
   `filament_colour[i]`, space-split `filament_multi_colour[i]` (falling back to the primary when
   empty), and `gradient = colours.size() > 1 && filament_colour_type[i] == "0"`
   (`:90-104`). It is passed as `std::optional<FilamentColorPickerValue> ordered_color`
   (`FilamentPickerDialog.cpp:87-88`); it is only an initial seed for "+ More Colors".
6. `LoadFilamentData(fila_id)` returns false when there is no colour-code map for the id or its map
   is empty (`FilamentPickerDialog.cpp:230-247`). The handler then falls back to
   `show_default_color_picker()` (`:943-945`) without showing the official dialog.
7. Otherwise `ShowModal()` runs. Only `wxID_OK && HasSelectionChanged()` writes (`:946-973`):
   - a custom selection from "+ More Colors" wins: `filament_color_picker_result(*custom)`
     provides `(colors, gradient)` and calls `sync_colour_config` (`:947-949`);
   - otherwise the selected official `FilamentColor` is written: if its set is non-empty, every
     colour is formatted `GetAsString(wxC2S_HTML_SYNTAX)` and `is_gradient` is
     `GRADIENT_CLR` (`:950-963`); if empty it falls back to `GetSelectedColour()` (the first
     colour of the current value, or invalid when empty) and writes one solid colour (`:964-971`).
   Cancel, an unchanged selection, or a closed dialog writes nothing.
8. After all branches the handler queues `EVT_FILAMENT_COLOR_CHANGED` with the slot index
   (`:977-979`). That event runs even when the user cancelled or the fallback dialog was cancelled;
   `on_filament_color_changed` clears `ams_multi_color_filment[slot]`, recomputes flush volumes when
   `auto_calculate_flush != "disabled"`, and refreshes the mixed-filament list
   (`Plater.cpp:14124-14141`).

## 2. What the window shows

`FilamentPickerDialog` is a `DPIDialog` titled **"Select Filament"** (`FilamentPickerDialog.cpp:87-103`)
with `wxBORDER_NONE | wxFRAME_NO_TASKBAR | wxFRAME_SHAPED`, white background, rounded shape
(`CreateShapedBitmap`/`SetWindowShape`, `:189-228`). It is positioned just right of the sidebar
(`sidebar.x + sidebar.width + 10 DIP`, `sidebar.y + 80 DIP`, or centred when there is no parent,
`:142-154`). It is draggable by its background (`:576-578`, `:651-700`). On GTK the shape is applied
after window creation (`:164-166`). A 50 ms timer checks whether a click landed on the main window
outside the dialog; if so it starts five flashes (ten steps of 50 ms alternating transparency
`120`/`255`, `:73-86`, `:728-767`, `:800-856`). The web dialog does not need a native shaped frame,
but the same content, labels and focus behaviour are the target; whether the outside-click flash
becomes a CSS animation or is omitted as a native-window artefact is a decision for the web plan.

Layout built in the constructor (`:107-141`):

- **Preview panel** (`:249-283`, always present, even when data loading failed):
  - a `COLOR_DEMO_SIZE` 50×50 DIP preview bitmap created with
    `create_filament_bitmap(colors, size, gradient)` from the current `FilamentColor` (set order);
    when there are no colours it passes a single `wxNullColour` and `gradient=false`
    (`CreateColorBitmap`, `:266-283`);
  - the info box uses the bold name label, optional `(code)` next to it, and a grey
    (`#808080`) type label below with a 220 DIP width and ellipsis (`:285-337`).
- **Info labels** (`SetupLabelsContent`, `:339-364`):
  - the type label is the passed `fila_type` (the preset label after `remove_suffix_modified`);
  - if the current colour matched an official entry by name, the bold label is that entry's
    localized name and the next label is `(<fila_color_code>)` (for example `(10300)` from the
    JSON `fila_color_code`; the separate JSON `color_code` field such as `"A0"` is not read by the
    picker); the lookup
    uses the current `FilamentColor` against the id's map, so a colour that merely shares a name
    without matching the stored key does not get a code;
  - otherwise, when the current colour has no matched name: zero colours → `"Null Color"`, one
    colour → the colour as `#RRGGBB`/`#RRGGBBAA` HTML syntax, more than one → `"Multiple Color"`.
- An **`"Official Filament"`** separator header in grey (`#808080`) with a centred 1 px horizontal
  line on each side (`:366-377`).
- **Colour grid** (`:379-495`), only when `m_cur_color_codes` and its map exist:
  - a vertical-only scrolled window; `COLS = 9`, `MAX_VISIBLE_ROWS = 7`, button size 30×30 DIP,
    bitmap 24×24 DIP, `GRID_GAP = 2 DIP` (`:49-53`); every cell is a `wxBitmapButton` with the
    swatch bitmap, centred in the 30 DIP button (`OnButtonPaint` draws the selected border inside
    that rect, `:697-726`); the surrounding button background is the theme white;
  - entries are iterated in `FilamentColor2CodeMap` (`std::map<FilamentColor, FilamentColorCode*,
    EncodedFilaColorEqual>`) order (`EncodedFilament.hpp:122-155`):
    1. number of distinct colours ascending (`ColorCount`);
    2. `ColorType` ascending: `SINGLE_CLR=0`, `MULTI_CLR=1`, `GRADIENT_CLR=2`;
    3. the colour sets compared in `wxColorSorter` order: HSV `h`, then `s`, then `v`, then alpha,
       each ascending; the sets' iterated sequences are compared element by element;
    4. equality is the same comparison; `AddColorCode` uses `emplace`, so on a duplicate key the
       **first** entry in the file wins (`EncodedFilament.cpp:228-231`);
    - `wxColourToHSV` uses `r/g/b / 255.0`, `maxc/minc/delta`, the wx hue branch (`:27-61`);
      `AddColor` keeps both the sorted set and a catalog-order `m_color_list` (`GetColors()`,
      `:89-98`), but the picker builds its bitmaps from the set (`m_colors.begin()...
      m_colors.end()`), so gradients and multi-colour swatches in this dialog use HSV-sorted colour
      order, not the JSON array order;
  - each button's tooltip is the localized entry name (`GetFilaColorName`, `:181-190`):
    app-config `language` before `_` (`zh_CN` → `zh`), else `en`, else `"Unknown"` when no name
    exists;
  - initial selection: the constructor looks up `GetFilaColorName(fila_id, fila_color)` and stores
    it in `m_cur_color_name` (`:98-100`). During grid build, the first entry whose localized name
    equals `m_cur_color_name` (case-sensitive string comparison; an empty current name never
    matches) is taken as the selected button, replaces `m_cur_filament_color` with that entry's
    colour, updates the preview and gets the selected border (`:440-456`). The comparison is by
    name, not by colour equality; with duplicate localized names the first entry in map order wins;
  - clicking a grid button (`:459-468`): sets `m_selection_changed = true`, clears
    `m_ordered_color` and `m_custom_selection`, sets `m_cur_filament_color` to that entry, updates
    preview and labels (`UpdatePreview`, `:497-522`), and moves the selection border to the clicked
    button (`UpdateButtonStates`, `:549-565`; border colour is `#009688`, width 2 px, `:697-726`);
  - when scrolling is needed the visible minimum is 7 rows high and the scroll step is one row
    (button height + 2 DIP, `:473-489`). Current data has at most 38 entries for one id, so the
    maximum is 5 rows and the scrollbar never appears with 2.5.5's file.
- **`"+ More Colors"`** button (`:567-571`, label `"+ " + _L("More Colors")`, regular expanded
  style), always present even when loading failed (`:126-131`). Its click handler (`:587-631`):
  - stops outside-click detection;
  - builds the initial value: `*m_ordered_color` when present, else the current colours in set
    order as `GetAsString` strings plus `gradient = (color_type == GRADIENT_CLR)`;
  - opens the existing `ColorPickerDialog` with `{true, true}` (gradients and alpha),
    `preserve_multi_color = !filament_color_picker_selection(current)`, and `m_more_btn` as parent;
  - resumes detection after the modal closes;
  - if the result encodes the same bytes as the initial value, does nothing;
  - otherwise stores `m_custom_selection = selected`, `m_ordered_color =
    filament_color_picker_result(*selected)`, sets `m_selection_changed = true`, replaces the
    current set with the selected colours (the dialog's ordered `colours` vector; a custom colour is
    `SINGLE_CLR` when solid or `GRADIENT_CLR` when gradient—never `MULTI_CLR`), updates the preview
    with `UpdateCustomColorPreview` (`:524-547`: bitmap, label is the ordered colours joined by
    `" / "` in hex, the `(code)` label cleared), and clears the grid button selection.
  - A custom selection is written through `filament_color_picker_result` later; its gradient is
    preserved as chosen by that dialog.
- **OK / Cancel** `DialogButtons({"OK", "Cancel"})` (`:133-135`, events `:633-642`). OK ends with
  `wxID_OK`; Cancel ends with `wxID_CANCEL`. The dialog has no title-bar buttons because of the
  shaped borderless frame.

Texts from this window and the surrounding handler (all in `OrcaSlicer.pot` unless noted):
`"Select Filament"`, `"Custom Color"`, `"Official Filament"`, `"More Colors"` (rendered as
`"+ More Colors"`), `"Null Color"`, `"Multiple Color"`, `"Unknown"`; the type line is data.

### Swatch bitmaps (`FilamentBitmapUtils.cpp:349-470`)

- A 24×24 DIP bitmap marks a grid cell, 50×50 DIP the preview. All outputs are opaque 24-bit RGB
  after alpha compositing.
- `create_filament_bitmap(colors, size, force_gradient)` returns invalid for empty colours or
  non-positive size (`:456-458`). With `force_gradient && colors.size() >= 2` it always draws the
  east-west gradient (`:460-462`), regardless of count. Otherwise count decides: 1 single (`:465`),
  2 dual (`:466`), 3 triple (`:467`), 4 quadruple (`:468`), 5+ gradient (`:469`).
- **Transparency:** any input colour with alpha < 255 triggers a checkerboard under the full rect:
  squares of `max(1, height / 5)` DIP, base white and `#D9D9D9` squares offset by one square
  (`:135-152`, `:306-325`). The colour is drawn over it with normal `wxDC` alpha blending. The
  checkerboard is drawn flat across the rectangle, not clipped to a rounded outline (this window's
  cells are square).
- **Single** (`:349-379`): fills the whole rect; in light mode a pale colour (`R > 224 && G > 224
  && B > 224`, not transparent) gets a 1 px `#828280` border; in dark mode a dark colour (`R < 45 &&
  G < 45 && B < 45`, not transparent) gets a 1 px `#CFCFCF` border. No border for transparent
  colours.
- **Dual** (`:381-396`): left half `width / 2` (integer floor) colour 1, right remainder colour 2.
- **Triple** (`:398-418`): widths `width / 3`, `width / 3`, remainder.
- **Quadruple** (`:420-442`): `half_width = (width + 1) / 2`, `half_height = (height + 1) / 2`;
  top-left, top-right, bottom-left, bottom-right in input order; right/bottom remainder fills the
  odd pixel.
- **Gradient** (`:444-454`, interpolation `:93-118`): for each x pixel, position is
  `x * (count - 1) / (width - 1)` (0 when width is 1), floor gives segment index, fraction `t`;
  each channel is `a + (b - a) * t + 0.5` truncated to `u8`; pen transparent and one full-height
  rectangle per x. The last x maps to the last two colours at `t = 1`.

## 3. Resource files, sizes and licence

The picker needs two tracked resource files from the OrcaSlicer checkout:

| File | Bytes | Lines | SHA-256 |
| --- | ---: | ---: | --- |
| `resources/profiles/BBL/filament/filaments_color_codes.json` | 231442 | 7658 | `5af6c01befa0a3cd67b604869671ce05a1caf4df2bf473df644554ce98d559b4` |
| `resources/printers/bambu_filament_ids.json` | 13443 | — | `9793a1298e220a986ef08146ea20d194c512af2277ee1a1eddc07011ee109c19` |

Facts about `filaments_color_codes.json` (2.5.5 `3c88cf761e`):

- root is `{"data": [...]}` with 318 entries;
- `fila_color_type`: 298 `"单色"` (single), 13 `"渐变色"` (gradient), 7 `"多拼色"` (multi); an
  unknown/missing type stays `SINGLE_CLR` (`EncodedFilament.cpp:115-125`); lengths in the file are
  298 entries with 1 colour, 19 with 2 colours, 1 with 4 colours (no entry over 4 in this file);
- 46 distinct `fila_id` values (`GFA00` …), max 38 entries for one id; sample keys per entry:
  `fila_color_code` (displayed in parentheses, for example `"10300"`, `"10900"`), `fila_id`
  (`"GFA00"`), `fila_color_type` (Chinese literals above), `fila_type` (`"PLA Basic"`),
  `fila_color_name` with 12 language keys `de, en, es, fr, hu, it, ja, ko, nl, pt, sv, zh` (every
  entry has `en`), `color_code` (Bambu code such as `"A0"`/`"M0"`; present in the JSON but ignored
  by `EncodedFilament`), and `fila_color` as an array of `#RRGGBBAA` strings;
- parser details to preserve (`EncodedFilament.cpp:95-162`): look for `data`; skip an entry whose
  `fila_color` yields no colour (strings of length ≤ 3 such as `"#0"` are skipped); `wxColour`
  parses `#RRGGBB`/`#RRGGBBAA`; missing `fila_type`/`fila_color_code` become empty strings; missing
  `fila_id` becomes empty (and is skipped only indirectly by map lookup); duplicate colour keys are
  ignored after the first `emplace`; parse errors abort loading and leave the map empty, which
  makes `LoadFilamentData` false and silently selects the plain picker (in release; debug has an
  assertion);
- path resolution (`EncodedFilament.cpp:28-35`): first `data_dir()/system/BBL/filament/
  filaments_color_codes.json`, else `resources_dir()/profiles/BBL/filament/
  filaments_color_codes.json`. A vendor installed from a `.opc` preset cache has no `system/BBL`
  copy, so the bundled copy is the normal source. Ares has no installed vendor OPC layer; its
  source is the packaged resource table.

`bambu_filament_ids.json` (`resources/printers/`, 100 `filaments` entries in 2.5.5) maps Orca
filament ids (`OF...`, key) to `{"bambu_id": "GF...", "name", "type", "vendor"}` plus
`bambustudio_commit`/`generated`/`source` metadata. Lookup is tried twice: directly with the
passed id, then with `BBLPrinterAgent::bambu_filament_id(id)` (`EncodedFilament.cpp:55-64`).
Ares already parses this file in `crates/ares-core/src/profiles/catalog/bambu_ids.rs` through
`Catalog::load_bambu_filament_ids` (`crates/ares-core/src/profiles/catalog.rs:192-197`), loaded
from `resources/printers/bambu_filament_ids.json` in the CLI
(`crates/ares-cli/src/project_presets.rs:86-89`). The core catalog map must expose its reverse
lookup (`OF -> GF`) to the colour-library query, and the same resource must be loaded in the
browser/wasm catalog path. `from_orca_filament_id` is only consulted by the GUI when a network
agent is live; otherwise the dialog's own fallback lookup covers non-GFA ids.

### Sparse checkout, CI and packaging

- The CI sparse checkout action `.github/actions/checkout-orca-sparse/action.yml` already includes
  both `resources/profiles` and `resources/printers` in its default `paths` (lines 12-13), so CI
  already fetches both files. `resources/profiles` is needed for presets; `resources/printers` is
  already fetched but no profiles package build reads `bambu_filament_ids.json` except the CLI.
- A local sparse OrcaSlicer checkout made with only `src/libslic3r` and similar paths can lack
  `resources/profiles/BBL/filament/filaments_color_codes.json`; a developer worktree must include
  `resources/profiles` and `resources/printers` or read the file through Git. No CI sparse-path
  change is needed for the two files themselves; the CI cache key is the hash of the path list, so
  adding any new path (for example a generated manifest) would change
  `orca-sparse-v1-<commit>-<hash>`. Do not add a new path unless a file outside `resources/profiles`
  and `resources/printers` is required.
- `web/packages/ares-profiles/scripts/build-profiles.mjs` reads the vendor index file and each
  `sub_path` listed in its `filament_list`/`process_list`/`machine_list`/`model_list` groups
  (`:1-2`, `:43-47`, `:75-77`). W36 batch 10e added on-demand file exports
  (`loadVendorAsset`/`loadBedTypeAsset` for bed model/texture and bed-type SVG files under
  `dist/files/`) and `FILAMENT_ID_TABLE` (the existing filament ids for Create Filament collision
  checks), but `filaments_color_codes.json` is **not** a `sub_path` of `BBL.json` and
  `bambu_filament_ids.json` is outside `resources/profiles`, so the profiles bundle does not contain
  either file today; `FILAMENT_ID_TABLE` is not the Orca-to-Bambu id map. The port must choose
  either:
  - a core/wasm-side parsed table (for example the existing compressed data pattern in
    `crates/ares-core/src/filament_mixer/data/`, included at build time or delivered through the
    profiles package as an extra non-index JSON export) with the browser reading the same table
    through wasm; or
  - a dedicated module export in `ares-profiles` that reads both files by path and exposes them
    to the web state layer.
  In both cases the build/test fixture must copy the two OrcaSlicer files and the Ares web
  `build` must not depend on a local checkout at runtime. Keep the query in core (or a pure TS
  model) so the colour sorting, duplicate-key first-wins and name fallback are testable without a
  browser.
- Licence: `filaments_color_codes.json` and `bambu_filament_ids.json` have no per-file licence
  header; both are tracked in `SoftFever/OrcaSlicer` whose `LICENSE.txt` is GNU AGPL-3.0 (Ares
  already keeps `LICENSES/AGPL-3.0.txt` and attributes OrcaSlicer resources in
  `THIRD_PARTY_NOTICES.md`, e.g. lines 31 and 199). The handler comment says the JSON is downloaded from Bambu
  (`PresetComboBoxes.cpp:928-930`) and `bambu_filament_ids.json` carries `bambustudio_commit`. Before shipping a copied table in the web bundle, record the two file
  hashes, the upstream commit `3c88cf761e`, and the AGPL-3.0 attribution in
  `THIRD_PARTY_NOTICES.md`; do not strip the file's metadata or invent a permissive licence for
  it. If distribution of the copied Bambu data is not desired, the parser can still use the
  checkout copy for original-oracle tests while the shipped web build reads the profiles export.

## 4. What OK writes, undo and the slice result

- **Write** (`sync_colour_config`, `PresetComboBoxes.cpp:1629-1663`): clones the project-config
  string options `filament_multi_colour`, `filament_colour_type`, `filament_colour`, resizes each
  to `slot + 1`, joins the chosen colours with single spaces (`clr + " "` then `pop_back`), sets:
  - `filament_multi_colour[slot] = join(colors, " ")`;
  - `filament_colour[slot] = colors[0]`;
  - `filament_colour_type[slot] = is_gradient ? "0" : "1"`.
  It copies the three options into a new config, applies them to `project_config`, marks the
  project dirty from presets, calls `PresetBundle::export_selections` (which stores
  `filament_colors`, `filament_multi_colors`, `filament_color_types` under the printer section in
  app config, `PresetBundle.cpp:4497-4506`), refreshes the combo, and calls `on_config_change`.
- **Official colours order**: the handler writes `fila_color.m_colors` in the set's HSV-sorted
  order for multi and gradient entries (`PresetComboBoxes.cpp:957-963`); custom colours come from
  `filament_color_picker_result`, which preserves the picker's stored/selected order and strips
  `FF` alpha (as cited in `web-slot-colour-picker.md`). This is the
  source behaviour to reproduce, even though the JSON order and `GetColors()` differ.
- **Event**: `EVT_FILAMENT_COLOR_CHANGED` is queued after the handler even without a write
  (`:977-979`); it clears the AMS multi-colour entry for the slot, recalculates flush volumes
  unless disabled, and refreshes mixed-swath rows (`Plater.cpp:14124-14141`).
- **Undo**: a colour edit takes no undo snapshot, as upstream (`web-slot-colour-picker.md`,
  "Superseded (user, 2026-12-12)"). In Ares it goes through the existing `recolourSlot` /
  `commitSlotEdit` path; do not add a snapshot in this task.
- **Slice result**: `filament_colour` is in the list of options that only invalidate the G-code
  export step (`Print.cpp:273-330`, entry at `:320`); `filament_multi_colour` and
  `filament_colour_type` are not in that list, but `filament_colour_type` is explicitly excluded
  from the config block written to G-code (`GCode.cpp:8402`); `filament_colour` is serialized into
  the config block (`GCode.cpp:8425`) and used as the extruder/filament colour in G-code preview
  metadata (`GCodeProcessor.cpp:3625-3629`). The project's saved 3MF keeps all three options; the
  slice output is unchanged until the next slice and then reflects the new `filament_colour`
  (and flush matrix if recomputed). The existing web slot-colour picker already proves the save,
  reopen and G-code path in `web/e2e/slotColourPicker.spec.ts`.

## 5. What Ares has today

- **Plain colour picker**: `web/app/src/sidebar/ColourPickerDialog.tsx` and its model
  `colourPickerModel.ts` port `ColorPickerDialog` (solid/gradient up to 7 colours, alpha, hex/RGB/
  HSL fields, gradient editor, preserve multi-colour, changed-only OK). During TODO 823 it gained
  optional `allowGradient`, `allowAlpha` and `onResult` props so "+ Add Material" in the Import
  Model dialog reuses it without a copy. The port's doc is `docs/architecture/web-slot-colour-picker.md`.
- **Slot swatch and edit**: `web/app/src/sidebar/FilamentSection.tsx` renders the physical row's
  colour button (lines 132-150, `data-testid="filament-swatch-N"`, tooltip
  `"Click to select filament color"`) and opens `ColourPickerDialog` for every preset currently
  (`:184-187`); the comment at `:130` cites `PresetComboBoxes.cpp:913-981` but does not yet branch
  on `"Bambu"`. `web/app/src/state/filamentColours.ts` has `SlotColours` (`primary`, `colours`,
  `gradient`), `slotColours`, `swatchStyle` (single, east-west gradient, equal bars) and
  `recolourSlot`, which calls `commitSlotEdit` (`colour` or `colour_keep_flush`) and handles the
  session's flush recomputation and export.
- **Gradient swatches**: `origin/w41/todo812-gradient-swatches-0101b` commits `60e9703821` and
  `4adbe6f44d` (not in the merged 10e tip) add `SlotColours.ramp`, `rampInk`, `mixed_gradient_ramp`
  consumption from core's `gradientRamp`, and `docs/architecture/web-gradient-swatches.md`; this
  is still a branch and must not be duplicated by the FilamentPicker work. The official picker's
  swatches differ (single/dual/triple/quad/gradient with checkerboard and 1 px borders); reuse the
  same state helpers where possible, not a new colour model.
- **Colour tables**: core has the filament mixer tables and `blend_color_multi`, and the profile
  catalog has `BambuFilamentIds` (`crates/ares-core/src/profiles/catalog/bambu_ids.rs`) with
  `load_bambu_filament_ids`; the CLI loads `resources/printers/bambu_filament_ids.json`. There is
  no `filaments_color_codes.json` parser, query, or `bambu_filament_id` reverse lookup exposed to
  wasm yet. `ColorDecomposeSupport.cpp:164` also reads the colour-code JSON directly for base
  colours (the TODO 823 decomposition recipe hard-codes the CMYW/RYBW bases in core), so the query
  module can serve both later if kept general.
- **Sidebar / dialog primitives**: `FilamentSection.tsx` uses a `<dialog>`-based modal pattern via
  `ColourPickerDialog`; the 44 px touch target and 390×844 phone rules are already tested in
  `web/e2e/slotColourPicker.spec.ts` and `colourImportMix.spec.ts`. The shared `ColourPickerDialog`
  is the only colour picker; the official picker must not copy it.
- **Doc gap**: `web-slot-colour-picker.md` lists `FilamentPickerDialog` under "Deferred" and says
  the web uses the default picker for every preset; that statement and the `FilamentSection` branch
  are what this task replaces.

## 6. Steps

1. **Resource query and table** — add a core parser for `filaments_color_codes.json` (including
   `fila_type`, `fila_color_code`, `fila_color`, `fila_color_name`, `fila_color_type`, skip/duplicate
   rules, `FilamentColor` HSV ordering and first-wins map), the Bambu id reverse lookup, and the
   language/name fallback; wire the data into wasm/profiles and expose a read-only query. Verify:
   core tests on a small fixture plus the full 2.5.5 resource if available (318 entries, 46 ids,
   first sample order), and wasm/browser round-trip.
2. **Swatch renderer** — port `create_filament_bitmap` (single/dual/triple/quad/gradient,
   checkerboard, light/dark borders, east gradient rounding) as a pure renderer/component used at
   24 and 50 DIP; keep existing `swatchStyle` for sidebar rows or reuse W41's ramp when it lands.
   Verify: pixel-level tests for each count, gradient endpoints, alpha checkerboard, border cases.
3. **Picker dialog component** — build the official picker with the preview panel, name/code/type
   labels, `"Official Filament"` separator, 9-column grid (30 DIP buttons/24 DIP bitmaps, tooltip,
   selection border `#009688`, click resetting custom state), `"+ More Colors"` reusing
   `ColourPickerDialog` with `{allowGradient: true, allowAlpha: true}`, OK/Cancel, and the 320/390 px
   layout; native shaped-frame dragging/flashing are web decisions, not blockers.
   Verify: browser tests for initial colour, grid selection, custom selection, cancel/unchanged and
   accessibility/touch sizes.
4. **Opening condition and write** — in `FilamentSection.tsx`, choose the official picker only when
   `remove_suffix_modified(preset label).startsWith("Bambu")` and the id resolves to a non-empty
   colour-code map (with `"GFA00"` fallback and Bambu-id translation); otherwise keep the plain
   picker. On OK with a change, write through the existing `recolourSlot`/`commitSlotEdit` path
   (official set-order colours or custom result, `"0"`/`"1"`, no undo snapshot); keep the existing
   event-equivalent flush/AMS refresh behaviour. Verify: saved 3MF values and G-code bytes against
   OrcaSlicer 2.5.5 oracle for official single/gradient/multi, custom "+ More Colors", non-Bambu
   fallback, missing-data fallback, cancel/unchanged.
5. **Texts and documentation** — use only `OrcaSlicer.pot` strings for the dialog
   (`uitexts.sh` check), update `web-slot-colour-picker.md` (remove the deferral, record the split
   between official and default picker), add the resource hashes/attribution to
   `THIRD_PARTY_NOTICES.md`, and record the plan/ARD for the table packaging choice. Verify:
   `uitexts.sh`, doc review, no missing labels.
6. **End-to-end evidence** — capture the original 2.5.5 window for a Bambu preset with the official
   grid and with "+ More Colors", save the reference projects, run the web spec alongside
   `slotColourPicker.spec.ts` (desktop and phone widths), and record slice/save/reopen outputs.

## Deferred / out of scope for this task

- Mixing UI, AMS panel and mixed-filament authoring (already separate decisions).
- Native wx shaped-window details if the web modal reproduces the content without them.
- Any change to profile/preset generation beyond loading the two resource files.
