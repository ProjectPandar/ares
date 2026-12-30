# Web plater: text and SVG shapes (Emboss / SVG gizmo)

TODO 728, step 1 table. Upstream is OrcaSlicer v2.5.5 commit
`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`. No code is changed by this table.

## 1. What the user can do (window actions and fields)

Upstream entry points are `src/slic3r/GUI/GUI_Factories.cpp`: the Add menu offers
`Add text` / `Add negative text` / `Add text modifier` (`:391-393`) and `Add SVG part` /
`Add negative SVG` / `Add SVG modifier` (`:397-401`), dispatched to `GLGizmoEmboss` /
`GLGizmoSVG` (`:639-640`, `:735-787`). The Add submenu also creates a new object when no
object is selected (`:743-747`, `ModelVolumeType::INVALID` becomes `MODEL_PART`).
Object context menus reopen the gizmo for Edit text / Edit SVG (`:1610-1622`, `:1655-1668`).
`GLGizmoEmboss` validates that the target type is part, negative part or modifier and
refuses a cut object (`GLGizmoEmboss.cpp:500-520`, `:545-566`).

### Text (GLGizmoEmboss.cpp)

| Field / action | Upstream lines | Default | Limits / UI | Effect on the volume |
| --- | --- | --- | --- | --- |
| Add text / negative / modifier; Edit text | `GUI_Factories.cpp:391-393,765,782-787,1619-1621` | — | part, negative, modifier; opens Emboss (T) | creates a text volume; empty text deletes it on close (`GLGizmoEmboss.cpp:1470-1488`) |
| Text (multiline) | `GLGizmoEmboss.cpp:523,1696-1705` | `"Embossed text"` (`:523,588-590`) | any UTF-8; unknown glyph shows `?` warning (`:1637-1688`) | recomputes mesh immediately on each edit (`process()`, `:1443-1468`) |
| Font / style | `GLGizmoEmboss.cpp:1075-1130,1829-1980`, `EmbossStyleManager.cpp:233-262,3265-3294` | wx system faces NORMAL/SMALL/ITALIC/SWISS/MODERN; bundled HarmonyOS Sans SC fallback (`:1104-1122`) | system fonts, or `.ttf/.ttc` via file chooser (`ALLOW_ADD_FONT_BY_FILE`, `:3265-3294`); TTC collection index (`:3145-3175`) | changing font, adding a font or choosing a collection clears glyph cache and re-embosses (`:3176-3185`) |
| Height (`size_in_mm`) | `GLGizmoEmboss.cpp:2742-2753`; `TextConfiguration.hpp:96`; `Emboss.hpp:321-329` | 10 mm (`FontProp(float line_height = 10.f)`) | 0.1..1000 mm (`:144`), input step 0.1 / 1 (`:2750`) | changes glyph scale and re-embosses immediately |
| Depth | `GLGizmoEmboss.cpp:2755-2771`; `EmbossShape.hpp:21-27` | 1 mm (`EmbossStyleManager.cpp:713-715`) | 0.01..1e4 mm (`:143`), input step 0.1 / 1 (`:2763-2769`) | changes extrusion depth; re-embosses immediately |
| Use surface | `GLGizmoEmboss.cpp:2872-2886`; `EmbossShape.hpp:27` | false | disabled for the only solid part; once true can be unchecked | resets `distance` and runs surface cut (`process()`) |
| Per glyph | `GLGizmoEmboss.cpp:2888-2937`; `TextConfiguration.hpp:45-46` | false (`FontProp` ctor) | disabled for the only solid part; once true can be unchecked | recomputes each glyph's placement/orientation (`process()`) |
| Alignment | `GLGizmoEmboss.cpp:2909-2946`; `TextConfiguration.hpp:50-56` | horizontal center, vertical center | 3×2 (left/center/right × top/center/bottom) | shifts/aligns the shape (`align_shape`, `Emboss.cpp:2041-2120`) and re-embosses |
| Char gap | `GLGizmoEmboss.cpp:2954-2977`; `TextConfiguration.hpp:23-25` | absent = 0 font points | real ±20000 (`:147`); slider ±ascent/2 (`:2954-2958`) | adjusts advance width; re-embosses on edit/slider release |
| Line gap | `GLGizmoEmboss.cpp:2979-2998`; `TextConfiguration.hpp:27-29` | absent = 0 font points | real ±20000 (`:148`); slider ±ascent/2; disabled single-line | adjusts line spacing; re-embosses |
| Boldness | `GLGizmoEmboss.cpp:3000-3013`; `TextConfiguration.hpp:31-34` | absent = 0 | real ±5e5 (`:145`); GUI slider ±0.5·ascent | offsets glyph contours (`Emboss.cpp:889-893`); re-embosses |
| Skew ratio | `GLGizmoEmboss.cpp:3015-3026`; `TextConfiguration.hpp:36-39` | absent = 0 | real ±100 (`:146`); GUI slider -1..1 (`:3018-3019`) | shears glyphs (`Emboss.cpp:894-903`); re-embosses |
| From surface (distance) | `GLGizmoEmboss.cpp:3028-3079`; `EmbossStyleManager.hpp:201-205` | absent = 0 mm | ±2·depth mm (`:3032-3033`); disabled when Use surface or only part | translates volume (`Text move` snapshot) and re-embosses if per-glyph |
| Rotation | `GLGizmoEmboss.cpp:3081-3124` | absent = 0° | -180..180° (`:150`) | rotates volume around emboss Z (`Text rotate` snapshot); surface/per-glyph re-embosses |
| Keep up | `GLGizmoEmboss.cpp:3127-3142` | true (`m_keep_up`) | lock/unlock, only multi-part | affects surface drag orientation, not shape alone |
| Set text to face camera | `GLGizmoEmboss.cpp:3179-3187` | — | button | reorients the volume toward the camera (transform only) |
| Operation (Join / Cut / Modifier) | `GLGizmoEmboss.cpp:2030-2113` | existing `ModelVolumeType` | Join=part, Cut=negative; Modifier hidden in Simple/SLA; last solid part cannot change | changes volume type immediately; takes `Change Text Type` snapshot, re-embosses only for part/negative transitions |
| Close | `GLGizmoEmboss.cpp:1470-1488` | — | — | empty/whitespace-only text removes the text volume (or whole object if it was the only part) |

### SVG window (`GLGizmoSVG.cpp`, slice D2)

Upstream v2.5.5. Every row below names its source line. Rows marked **slice E** are
documented here but are not shown in the D2 window (they need surface cut, the surface
drag/rotation gizmo, or camera-facing placement; the text slice deferred the same rows).

#### Ways in

| Entry | Source | Behaviour / browser entry |
| --- | --- | --- |
| Object menu `Add Part` / `Add Negative Part` / `Add Modifier` > `SVG` | `GUI_Factories.cpp:372-402,610-641,726-788` | `SVG` item under each submenu; `add_volume_with_gizmo(GLGizmosManager::Svg, type)` (`:754-762`); `INVALID` becomes `MODEL_PART` (`:743-745`). Browser: `AddVolumeMenu` `SVG` opens a hidden `<input type=file accept=".svg">` and adds the chosen file as that volume type. |
| Default menu `Add Primitive` > `SVG` (empty bed) | `GUI_Factories.cpp:1708-1715,610-641,786-787` | Default menu calls `append_submenu_add_generic(&m_default_menu, INVALID)` (`:1710`), which appends `SVG` (`:640`). Browser: `AddPrimitiveMenu` `SVG` picks a file and adds a new `MODEL_PART` object. |
| Command palette `SVG` / `Add Primitive` | `NativeCommands.cpp:419-428` | `add_primitive_svg` calls `MenuFactory::add_svg_volume(INVALID)`. Browser: same as the default menu entry (no separate command palette entry in D2). |
| `Edit SVG` on an SVG part (object menu, part context menu, object list, SLA object menu) | `GUI_Factories.cpp:1630-1672,1859-1864,2145,2161`; `Plater.cpp:14300-14304`; `GUI_ObjectList.cpp:1729` | Enabled only when one volume is selected and `volume->is_svg()` (`:1633-1646`); closes/reopens the SVG gizmo (`:1663-1668`). Browser: object/part context menu `Edit SVG` opens the SVG window for that volume. |
| Double click an SVG part in the 3D view | `GLCanvas3D.cpp:5622-5655` | When the current gizmo is Undefined/Move/Rotate/Scale/Emboss/Svg, a hovered volume with `emboss_shape` selects the volume and opens `GLGizmosManager::Svg` (`:5648-5655`). Browser: double click on a picked SVG volume opens the SVG window. |
| Drop one `.svg` file on the 3D view | `Plater.cpp:7848-7865,7173-7192`; `GLGizmoSVG.cpp:258-263` | Only when exactly one dropped file ends in `.svg` (case-insensitive); `emboss_svg` calls `create_volume(path, mouse_pos, MODEL_PART)`. Browser: `Shell` drop handler intercepts a single `.svg`, reads it, and adds a new `MODEL_PART` object (at the bed centre in D2 because the browser drop handler has no 3D mouse ray; the original uses the drop point). |
| Shortcut | `GLGizmoEmboss.cpp:395-409,819`; `GLGizmosManager.cpp:547-567` | Only Emboss sets `m_shortcut = Shortcut::GizmoEmboss` and handles `on_shortcut_key` (T). `GLGizmoSVG` has no `m_shortcut` and no `on_shortcut_key`; the SVG gizmo is reached by the menu, Edit SVG, double click or drop. No SVG shortcut is added in D2. |

#### Window rows

| Row / control | Text, tooltip | Default | Limits / units | Disabled / hidden | Effect / snapshot | Source | D2 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Preview | rasterised `shapes_with_ids` (`init_texture`); warning shapes outlined orange/red | shape image | max texture 256 px (`GuiCfg`) | shown when `svg_file.file_data != nullptr` | read-only preview | `GLGizmoSVG.cpp:1411-1460,975-1024` | shown (browser renders the SVG bytes as an image, warning shapes get an orange outline) |
| Warning icon + tooltip | icon only; tooltip joins nonempty `m_shape_warnings` with `\n` | none | one tooltip | shown only when `!m_shape_warnings.empty()` | read-only | `GLGizmoSVG.cpp:1479-1495,1140-1205` | shown |
| Filename + `.svg` | `get_file_name(path or path_in_3mf)`; `Unknown filename` if empty; grey `.svg`; tooltip `SVG file path is "%1%"` | basename without extension | path string | always shown; `draw_window` text if invalid state / no emboss / no svg / no data | read-only; upstream `get_file_name` drops the first character when the path has no `/` or `\` (`:2118-2141`) | `GLGizmoSVG.cpp:1462-1509,2118-2141` | shown; browser uses the basename and shows `Unknown filename` when both paths are empty |
| Reload button | `Reload SVG file from disk.` | hidden when `path` empty | icon | shown only when `path` nonempty; if file missing clears `path`, else reparses | reparses/re-embosses (`file_changed`) | `GLGizmoSVG.cpp:1513-1525,1655-1665` | **browser proposal: hide** (see file menu table) |
| File menu button | `Change file…`, `Forget the file path`, `Bake`, `Save as…` | closed | 4 entries | menu always shown; `Forget the file path` grey/disabled when `path` empty | see file menu table | `GLGizmoSVG.cpp:1527-1650` | shown with browser alternatives |
| Depth | label `Depth`; tooltip `Size in emboss direction.`; format `%.1f mm` (`%.2f in`) | 10 mm (`select_shape`) | 0.01..1e4 mm (`:107`), step 1, fast step 10; `apply(input, limits.depth)`; changed only when `!is_approx(input, value, 1e-4)` | always shown | changes `projection.depth`; re-embosses; snapshot `Emboss attribute change` (`EmbossJob.cpp:1066-1070`) | `GLGizmoSVG.cpp:1668-1705,2246-2250` | shown (number field, unit mm) |
| Size | label `Size`; tooltip `Scale also changes amount of curve samples (%1%)`; width tooltip `Width of SVG.`; height tooltip `Height of SVG.`; lock tooltip `Lock/unlock the aspect ratio of the SVG.`; reset tooltip `Reset scale` | bbox width × height × `shape.scale`; `m_keep_ratio = true` (`GLGizmoSVG.hpp:177`) | `limits.size` 0.01..1e4 mm defined (`:108`); locked UI slider 5..100 mm or 0.1..4 in (`:109-111,1752-1755`); unlocked width/height inputs `%.1f mm`/`%.2f in`; ratio guard `|ratio-1| >= 1e-5`, `ratio <= 1e4`, `ratio >= 1e-4` (`:1729-1740`); reset only when `scale_width/height` is set (`:1712,1817`) | always shown; locked shows slider, unlocked shows width + height inputs; reset button only when scaled | scales the volume X/Y (`selection.scale(rel_scale, ...)`); re-tessellates at `get_tessellation_tolerance(get_scale_for_tolerance())`; slider release/scale edit snapshots `Emboss attribute change`; reset restores scale 1 (`:1825-1852`) | `GLGizmoSVG.cpp:1707-1853`; `GLGizmoSVG.hpp:177` | shown: locked ratio slider (5..100 mm) + lock button; unlocked Width/Height number fields; Reset scale when scaled; one update at a time, latest wins |
| Use surface | label `Use surface` | false | checkbox | disabled for the only solid part unless already true (`:1857-1859`) | surface cut; re-embosses | `GLGizmoSVG.cpp:1855-1868` | **slice E** (not shown) |
| From surface | label `From surface`; tooltip `Distance of the center of the SVG to the model surface.`; reset tooltip `Reset distance` | absent = 0 mm | ±2·depth mm (`:1877-1878`); slider `%.2f mm` / `%.3f in` | disabled when `use_surface` or only solid part (`:1873-1874`); reset only when distance has value | translates volume along Z; snapshot `SVG move` (`:1922`) | `GLGizmoSVG.cpp:1870-1923` | **slice E** (not shown) |
| Rotation | label `Rotation`; slider `%.2f °`; tooltip `Rotate text Clockwise.`; reset tooltip `Reset rotation` | absent = 0° | -180..180° (`:113`); keep-up lock tooltip `Lock/unlock rotation angle when dragging above the surface.` (`:1983-1984`) | reset only when angle set; keep-up lock only when not only solid part (`:1970-1971`) | rotates volume around emboss Z; snapshot `SVG rotate` (`:1968`) | `GLGizmoSVG.cpp:1925-1988`; `GLGizmoSVG.hpp:174` | **slice E** (not shown) |
| Mirror | label `Mirror`; X tooltip `Mirror vertically`; Y tooltip `Mirror horizontally` | — | two icon buttons | always shown | mirrors volume around its centre; snapshot `Set Mirror` (`:2016`); updates angle if keep-up | `GLGizmoSVG.cpp:1989-2028` | shown (two buttons, same tooltips) |
| Face the camera | button `Face the camera` | — | button | always shown | reorients volume toward camera (transform only) | `GLGizmoSVG.cpp:1402-1409` | **slice E** (not shown) |
| Operation | legend/label `Operation`; radios `Join`, `Cut`, `Modifier`; tooltips `Click to change text into object part.`, `Click to change part type into negative volume.`, `Click to change part type into modifier.`, `You can't change a type of the last solid part of the object.` | existing `ModelVolumeType` | three radio buttons; `Modifier` hidden when printer is SLA or config mode is Simple (`:2058-2059`) | whole row hidden when `m_volume->is_the_only_one_part()` (`:1395-1398`); label grey if last solid part (`:2033-2037`); radios themselves not disabled; clicking when last solid part does nothing (`:2077`) | changes volume type; snapshot `Change SVG Type` (`:2081`); re-embosses only when changing from or to `MODEL_PART` (`:2084-2089`); reorders volumes and keeps the gizmo open on the same volume (`:2090-2107`) | `GLGizmoSVG.cpp:2030-2113,1395-1398` | shown (hidden for only solid part; Modifier hidden in Simple mode; snapshot `Change SVG Type`) |
| Separator / indent | — | — | — | separator before Operation only when row shown (`:1395-1398`) | layout | `GLGizmoSVG.cpp:1379-1398` | matched |

#### What closes the window

| Action | Source | Effect |
| --- | --- | --- |
| `Bake` in the file menu | `GLGizmoSVG.cpp:1589-1591,1339-1346` | `m_volume->emboss_shape.reset()` (mesh and volume stay, now an ordinary part) then `close()` toggles the SVG gizmo off (`open_gizmo(Svg)` on the current type) and `reset_volume()`. |
| Escape | `GLGizmosManager.cpp:899-910,439-455,457-461` | `reset_all_states()` calls `open_gizmo(current)` to close the current gizmo and `activate_gizmo(Undefined)`. Browser: Esc flushes the pending edit and closes. |
| Toolbar/gizmo switch, same-type toggle | `GLGizmosManager.cpp:457-461`; `GLGizmoSVG.cpp:552-566` | `on_set_state(Off)` resets the volume; `open_gizmo(Svg)` on the already-current type closes it. Browser: switching gizmo, Preview and slicing flush the pending edit and close. |
| Selection changes to no valid SVG volume | `GLGizmoSVG.cpp:569-572,1188-1210` | `data_changed` calls `close()` when `m_volume == nullptr`; `set_volume_by_selection` resets when nothing/non-SVG is selected. Browser: clicking empty space or another non-SVG volume closes after flushing; clicking another SVG volume switches to it. |
| `Bake`/`Save as`/`Change file`/`Forget` | `GLGizmoSVG.cpp:1537-1629` | `Save as`, `Change file` and `Forget` keep the window open; `Bake` closes (above). |
| `Done` button | — | The SVG window has no `Done` button (unlike `GLGizmoEmboss`); D2 adds none. |

#### 3MF storage of an SVG part (`bbs_3mf.cpp`)

| Stored item | Member / attribute | Source | Behaviour |
| --- | --- | --- | --- |
| Shape metadata tag | `<slic3rpe:shape>` | `bbs_3mf.cpp:475-486` (`SHAPE_TAG`, `SVG_FILE_PATH_ATTR="filepath"`, `SVG_FILE_PATH_IN_3MF_ATTR="filepath3mf"`, `SHAPE_SCALE_ATTR="scale"`, `UNHEALED_ATTR="unhealed"`, `DEPTH_ATTR="depth"`, `USE_SURFACE_ATTR="use_surface"`) | Written inside the volume's `<part>` in `Metadata/model_settings.config` (`:8414-8425`); `scale`, optional `unhealed="1"`, `depth`, optional `use_surface="1"`, `transform` (fix matrix) (`:10155-10185`). |
| SVG local path | `filepath` | `bbs_3mf.cpp:10130-10139`; `Plater.cpp:20443-20526` | Written only when `svg.path` is nonempty and `path_in_3mf` is nonempty; default export writes the basename (`export_full_path` false), full path only with that option. `Forget the file path` clears `path` but keeps `path_in_3mf` (`GLGizmoSVG.cpp:1557-1561`). `Save as` sets `path` to the chosen path and clears `path_in_3mf` (`:1617-1621`). |
| SVG member path | `filepath3mf` | `bbs_3mf.cpp:10130-10141`; `Plater.cpp:20443-20526` | Empty until publish assigns a unique member: `3D/<file>.svg`, or `_2`, `_3` … for duplicates (`Plater.cpp:20445-20464`); identical local paths reuse one member (`:20466-20478`); no path uses `unknown` (`:20516-20521`). If `path_in_3mf` is empty, shape XML omits both path attrs and no SVG member is written (`bbs_3mf.cpp:10132-10134`). |
| Embedded SVG bytes | zip member `3D/<file>.svg` | `bbs_3mf.cpp:10142-10152,2097-2098,2530-2532,3389-3412,4328-4358` | `to_xml` writes `svg.file_data` (or reads `svg.path` if file_data is null) into the archive at `filepath3mf`; loader treats every `3D/*.svg` as an SVG shape member (`MODEL_FOLDER="3D/"`, ends with `.svg`), stores it in `m_path_to_emboss_shape_files`, and attaches it to the volume whose `filepath3mf` matches (`:3399-3411,4346-4358`). Existing Ares load/export in `project/model_settings/parametric.rs`, `project/load/assemble/volumes.rs`, `project/export/xml.rs`, `project/export/xml/parametric.rs` and `export_3mf/emboss_shapes.rs` already round-trips these fields and members. |
| Volume mesh | ordinary 3MF `<mesh>` | `bbs_3mf.cpp:5427-5432,8414-8425` | The computed mesh is saved normally; shape metadata is authoritative when SVG data is available. Browser: session creates/updates mesh and metadata; save assigns `path_in_3mf` and embeds the bytes; loading an SVG part restores bytes and metadata. |

#### Warnings (`create_shape_warnings`, `GLGizmoSVG.cpp:1045-1205`)

| Warning text | Trigger | Source |
| --- | --- | --- |
| `Path can't be healed from self-intersection and multiple points.` | `!final_shape.is_healed` and a shape has `!is_healed` | `:1150-1153` |
| `Final shape contains self-intersection or multiple points with same coordinate.` | `!final_shape.is_healed` (index 0) | `:1155-1157` |
| `Shape is marked as invisible (%1%).` | `shape.flags` lacks `NSVG_FLAGS_VISIBLE` (e.g. `display:none`) | `:1162-1164` |
| `Fill of shape (%1%) contains unsupported: %2%.` | visible fill is present and any fill issue: `Opacity (%1%)` when `opacity - 1 + 1e-4 <= 0` (`:1070-1071`); `Color gradient (%1%)` when `fillGradient` is set (`:1074-1076`); `Undefined fill type` (`:1079`); `Linear gradient` / `Radial gradient` without gradient id (`:1080-1088`); `Open filled path` when fill is not `none` and the last path is not closed (`:1092-1094`) | `:1062-1101,1167-1171` |
| `Stroke of shape (%1%) is too thin (minimal width is %2% mm).` | visible stroke width `<= 1e-3 mm * scale`; then the stroke unsupported check is skipped (`continue`) | `:1173-1176` |
| `Stroke of shape (%1%) contains unsupported: %2%.` | visible stroke (`type != none`, width > `1e-5`) has `Opacity (%1%)` (`:1110-1111`), `Color gradient (%1%)` (`:1114-1116`), `Undefined stroke type` (`:1119`), `Linear gradient` / `Radial gradient` without gradient id (`:1120-1128`) | `:1103-1136,1178-1180` |
| File validation messages | `File does NOT exist (%1%).`, `Filename has to end with ".svg" but you selected %1%`, `Nano SVG parser can't load from file (%1%).`, `SVG file does NOT contain a single path to be embossed (%1%).` | `GLGizmoSVG.cpp:2263-2287` |

#### Browser file menu proposal (D2)

A browser has no local filesystem path. The stored `filepath` is a descriptor (from the
uploaded file name or the 3MF `filepath` attribute), not a readable disk path. D2 proposes:

| Original entry | Source | Browser behaviour (proposed) |
| --- | --- | --- |
| Reload button | `GLGizmoSVG.cpp:1513-1525` | Hide the refresh button: there is no local file to re-read; a loaded 3MF already carries `file_data`, and `Change file…` replaces the bytes. (Alternative if the Lead prefers a visible disabled button: show it disabled with the original tooltip.) |
| `Change file…` | `:1537-1547` | Open a hidden `<input type=file accept=".svg">`; read bytes and `file.name`; reject a non-`.svg` name with `Filename has to end with ".svg" but you selected <name>`; parse and reject empty shapes with the original message; replace `file_data`/`path`, clear `path_in_3mf`, republish a unique `3D/<name>.svg`, regenerate mesh, snapshot `Emboss attribute change`. |
| `Forget the file path` | `:1549-1565` | Same state change: clear only `path`, keep `path_in_3mf` and bytes; grey/disabled when `path` is empty; tooltip `Do NOT save local path to 3MF file.\nAlso disables 'reload from disk' option.` (the reload row is hidden in the browser). |
| `Bake` | `:1586-1595` | Same: clear `emboss_shape` (mesh stays, no longer editable), close the window, snapshot. |
| `Save as…` | `:1597-1629` | Browser cannot show the native save dialog: create a `Blob` from the current `file_data` and click an `<a download="<basename>.svg">` (browser download); set `path` to that downloaded file name and clear `path_in_3mf`, republish a unique member; keep the window open; tooltip `Save as SVG file.` The page cannot know if the user cancels the browser download, so the descriptor is updated when the download is triggered. |

The filename tooltip stays `SVG file path is "<stored path>"`; if both `path` and
`path_in_3mf` are empty the filename is `Unknown filename`.

Both windows also show warnings/errors: unknown font (`GLGizmoEmboss.cpp:1308-1325,3306-3355`),
unknown glyph (`:1675-1676`), invalid SVG path/shape (`GLGizmoSVG.cpp:1058-1140,2260-2291`),
and validate the provider font file before use. All numeric edits are immediately applied
to the mesh and snapshot names are `Text move`, `Text rotate`, `Set Mirror` / `SVG move`,
`SVG rotate`, `Change Text Type`, `Change SVG Type`; slider release takes the edit snapshot
(`GLGizmoEmboss.cpp:3072-3077,3118-3124`; `GLGizmoSVG.cpp:1825-1852,1925-1988`).

## 2. Which code makes the shape and stores it

| Upstream piece | Lines | What it does | Ares today | Port size |
| --- | --- | --- | --- | --- |
| `EmbossShape.hpp` (`EmbossProjection`, `ExPolygonsWithIds`, `HealedExPolygons`, `EmbossShape`, `SvgFile`) | `:21-145` | shape cache, depth/use_surface, `scale`, `fix_3mf_tr`, SVG path/path-in-3mf/file data | metadata types mirrored in `crates/ares-core/src/project/model_settings/parametric/types.rs:3-73`; load/save works | already present (only add runtime shape fields/caches in core) |
| `TextConfiguration.hpp` (`FontProp`, `EmbossStyle`, `TextConfiguration`) | `:21-189` | text style/font descriptor, height, gaps, boldness, skew, collection, per-glyph, align, 3MF duplicate fields | mirrored in `types.rs:16-73`; 3MF XML read/write in `parametric.rs:146-353` and `export/xml/parametric.rs:20-112`; round-trip tests `export_3mf/emboss_shapes.rs` | already present |
| `Emboss.cpp` font loading (`create_font_file`, `load_font_info`, `get_font_info`, `get_line_height`, `letter2glyph`, `get_glyph`, `text2vshapes`, `text2shapes`) | `:103-124,284-306,779-910,1262-1470` | stb_truetype parsing, TTC index, glyph flattening (`flatness = ascent*0.0125/size_mm`, `:856-870`), non-zero/winding heal, char gap, boldness offset, skew, lines, newline splitting, alignment, per-glyph IDs; `SHAPE_SCALE=0.001`, heal iterations 10 (`:49-54`) | absent in core; only metadata saved | large |
| `Emboss.cpp` heal/geometry (`heal_polygons`, `heal_expolygons`, `heal_dupl_inter`, `remove_spikes`, `remove_small_islands`, `divide_segments_for_close_point`, `union_with_delta`) | `:327-775,1340-1365` | union, duplicate/intersection/spike cleanup, island removal, fallback bounding rect when unhealed | Ares has Clipper2/`ExPolygon` primitives but no emboss healer | large (port or reuse existing clipper helpers) |
| `Emboss.cpp` 2D→3D and projection (`IProjection`, `ProjectZ`, `OrthoProject`, `create_transformation_onto_surface`, `polygons2model_unique/duplicit`, `polygons2model`, `TextLine`, `sample_slice`, `calculate_angles`) | `Emboss.hpp:273-448`; `Emboss.cpp:1592-1728,1737-1985,1985-2120` | front/back offset by depth, orthographic extrusion, per-glyph placement on surface, text line sampling/angles | absent | large |
| `NSVGUtils.cpp` (`nsvgParse`, `init_image`, `create_shape_with_ids`, `linearize_path`, `need_flattening`, `flatten_cubic_bez`, `fill_to_expolygons`, `stroke_to_expolygons`, `DashesParam`) | `:38-153,267-380,389-555`; `NSVGUtils.hpp:25-45` | NanoSVG parse, visible fill/stroke shapes, cubic flattening tolerance 0.1 mm scaled (`GLGizmoSVG.cpp:125-128`), fill rule, dash/cap/join stroke offsets, heal, center SVG | absent (NanoSVG itself not vendored in Ares yet; SVG metadata/file data already retained and embedded in 3MF) | large |
| `GLGizmoSVG.cpp::select_shape` | `:2246-2317` | default depth 10 mm, use_surface false, parse check, reject empty shapes, default scale | absent | small wrapper once NSVG core exists |
| `EmbossJob.cpp` jobs (`create_mesh`, `create_mesh_per_glyph`, `update_volume`, `create_volume`, `cut_surface_to_its`, `create_projection_for_cut`, `create_emboss_projection`) | `:312-530,675-830,866-980,1055-1228` | creates/replaces volume mesh, per-glyph path, SAFE_SURFACE_OFFSET 0.015, default fallback mesh, surface-cut projection | absent | large |
| `CutSurface.cpp` (`cut_surface`, `cut2model`, `its_cut_AoI`, `its_mask`) | `:559-650,650-760,3743-...`; `CutSurface.hpp` | clips embossed 2D shape against source mesh with CGAL corefine, selects patches by projection distance/area, merges contours; builds surface mesh | absent | large |
| `Format/bbs_3mf.cpp` tags and importer/exporter | tags `:450-490`; imports `:3390-3411,3667-3670,4299-4360,5428-5432`; exporter `:8414-8425,10120-10200`; text/legacy text IO `:9920-10100` | stores `<slic3rpe:text>` style/prop attributes, `<slic3rpe:shape>` scale/unhealed/depth/use_surface/fix transform/SVG path + embeds SVG under `3D/Objects/*.svg`; legacy `text_info` fallback | loader/writer already in `model_settings/parametric.rs` and `export/xml/parametric.rs`; SVG extraction in `load/assemble/volumes.rs:102-103`; 3MF tests `export_3mf/emboss_shapes.rs` | already present (verify any missing legacy/fix-path cases) |
| `Format/bbs_3mf.cpp` save of computed mesh | `:5428-5432,8414-8425` | volume mesh itself is stored as ordinary 3MF mesh; metadata is authoritative only when font/SVG available | Ares saves/loads mesh normally | already present |

### NanoSVG features (slice D1)

| Feature | nanosvg / NSVGUtils behavior | Ares port |
| --- | --- | --- |
| Lenient XML tokenizer | tags, attributes, comments/PI ignored, unclosed tags tolerated (`nanosvg.h:241-460`) | `emboss/svg/xml.rs` |
| Units and DPI | `px`, `pt`, `pc`, `mm`, `cm`, `in`, `%`, `em`, `ex` at 96 dpi; SVG parsed with `"mm"` (`:789-806,1494-1545,2881-2925`; `NSVGUtils.cpp:146-154`) | `svg/style.rs` |
| `viewBox` and `preserveAspectRatio` | scale/translate, `none`/`meet`/`slice`, min/mid/max alignment (`:2592-2645,2881-2925`) | `svg/parse.rs` |
| Transforms | `matrix`, `translate`, `scale`, `rotate`, `skewX`, `skewY`, list premultiplication (`:460-552,1547-1694`) | `svg/transform.rs` |
| Basic shapes and paths | `path` commands M/L/H/V/C/S/Q/T/A/Z, relative forms, arcs, `rect` (rounded), `circle`, `ellipse`, `line`, `polyline`, `polygon` (`:1925-2590`) | `svg/path.rs`, `svg/path_commands.rs`, `svg/shapes.rs` |
| Presentation attributes and `style` | attribute order, `style` declarations, inherited `<g>` state, `display:none` sticky for subtree (`:1787-1913,2759-2820`) | `svg/style.rs`, `svg/parse.rs` |
| Paint | `none`, colour, `url(#id)` gradients; missing gradient resolves to none (`:1696-1707,821-906,2972-3000`) | `svg/style.rs`, `svg/parse.rs` |
| Gradients | `linearGradient`/`radialGradient`, stops, `xlink:href` references, `defs` (`:2647-2757,2972-3000`) | `svg/gradient.rs`, `svg/parse.rs` |
| Fill rules | `nonzero` and `evenodd` (`:1733-1741`, `NSVGUtils.cpp:411-427`) | `svg/flatten.rs` |
| Stroke | width, miter/round/bevel joins (bevel uses Clipper square), butt/round/square caps, miter limit (`NSVGUtils.cpp:502-555`) | `svg/flatten.rs` |
| Dash pattern | up to 8 values, odd repeat, dash offset, open/closed contours (`NSVGUtils.cpp:429-500`) | `svg/flatten.rs` |
| Opacity | shape `opacity` clamped 0..1; `fill-opacity`/`stroke-opacity` only alter colour alpha; opacity 0 still creates geometry and warns (`:1479-1485,1787-1892,1132-1205`) | `svg/style.rs`, `svg/flatten.rs` |
| Ignored elements | `text`, `image`, unknown elements produce no shapes; `<defs>` keeps only gradients/stops (`:2759-2820`) | `svg/parse.rs` |
| Broken/empty input | parser always returns an image; empty or broken input yields zero shapes (`:3002-3032`) | `svg/xml.rs`, `svg/parse.rs` |
| Curve flattening | cubic recursion with `get_tessellation_tolerance(scale)`, line shortcut, max level 10, y mirror (`NSVGUtils.cpp:270-388`; `GLGizmoSVG.cpp:125-129`) | `svg/flatten.rs`, `svg/path_commands.rs` |
| Heal and shape ids | fill/stroke heal with 10 iterations, ids `2*shape`/`2*shape+1`, final centring, warnings for invisible/opacity/gradient/open fill/thin stroke/unhealed (`NSVGUtils.cpp:38-74`; `GLGizmoSVG.cpp:1132-1205`) | `svg/flatten.rs`, `svg/warnings.rs`, `svg/mod.rs` |

Ares today has **no** font loader, glyph outline/flattening, text layout/alignment, SVG parser or
stroke/fill expansion, heal pipeline, 2D→3D extrusion, per-glyph projection, surface cut, or web
dialogs. Existing core code does preserve and round-trip `slic3rpe:shape` / `slic3rpe:text` XML and
the embedded SVG bytes.

## 3. Fonts

`OrcaSlicer/resources/fonts` contains six TTF files and `OFL.txt` (24 MiB total):

| File | Size | Licence / provenance |
| --- | --- | --- |
| `HarmonyOS_Sans_SC_Regular.ttf` | 7.9 MiB | Huawei Device Co., Ltd / Hanyi Fonts, version 1.0 (embedded copyright; no separate licence file in resources) |
| `HarmonyOS_Sans_SC_Bold.ttf` | 7.8 MiB | same family, Bold |
| `NanumGothic-Regular.ttf` | 4.0 MiB | NHN Corporation, SIL Open Font License 1.1 (`OFL.txt` header reserves Nanum/Gothic names) |
| `NanumGothic-Bold.ttf` | 3.9 MiB | same family, Bold |
| `Sarabun-Medium.ttf` | 89 KiB | Cadson Demak / The Sarabun Project Authors, SIL Open Font License 1.1 (license embedded in font) |
| `Sarabun-SemiBold.ttf` | 89 KiB | same family, SemiBold |

The original takes `HarmonyOS_Sans_SC_Regular.ttf` when the system offers no valid font
(`GLGizmoEmboss.cpp:1075-1130`, `:1104-1122`). The browser is that no-system-font case, so the
web default is **HarmonyOS_Sans_SC_Regular.ttf** (the original's exact fallback file, including
Chinese text); the other five files are also in the list. Fonts are copied from `OrcaSlicer/resources/fonts` into git-ignored
`web/app/public/fonts/` at web build time and loaded lazily when the Emboss dialog opens or a
project needs them: nothing of them goes into git, the WASM engine (size limit) or the first
page load. Opened user fonts are **not written into the 3MF** (the original
stores only the font description; embedding a font would change the format and raise licence
issues); keep opened font files in browser IndexedDB so they survive a reload.

When a project's font is missing, the original keeps the baked volume mesh and metadata, loads a
similar/fallback font, raises the `UnknownFont` warning
(`GLGizmoEmboss.cpp:1260-1325,3306-3355`), and disables text edits until a replacement font is
selected. Ares already loads the baked mesh; the web UI must show the same warning, keep the
saved shape/mesh, let the user pick a font they have, and produce a new shape only after an edit
with that chosen font. For SVG, the original keeps the SVG bytes embedded in the 3MF and warns on
unparsable/missing file (`GLGizmoSVG.cpp:1058-1140,2260-2291`); Ares already retains embedded SVG
bytes.

For slice A, `ttf-parser` is tried first (pure Rust, small) for tables, outlines and metrics. Only
what the probe shows different from `stb_truetype` is ported from it: contour order/start, compound
glyphs, CFF outlines, kerning, and `hhea` versus `OS/2` metrics. `stbtt_FlattenCurves` is ported
exactly because its points decide the mesh.

## 4. Slice proposal (each slice useful on its own)

The guess order is right in outline; the code changes the boundary as follows:

- **A — Core 2D text shape and orthographic mesh + original probe.** Port font file logic
  (`create_font_file`, `get_glyph`, `text2vshapes`, `text2shapes`), heal/union, line splitting and
  alignment, `polygons2model` orthographic extrusion (`Emboss.cpp`). Cover text, height, char/line
  gap, boldness, skew, alignment, collection; per-glyph placement is deferred to E because it needs
  `TextLinesModel`/surface normals. Probe: extend `tools/chain-probe` with an emboss executable that
  calls the upstream `Emboss::text2vshapes` and `Emboss::polygons2model` on deterministic requests;
  cases include Latin, Chinese, a missing character, multi-line with all nine alignments, char gap
  / line gap / boldness / skew with both signs, a TTC collection, an OTF with CFF outlines, very
  small and very large height (flattening tolerance), and overlapping glyphs with negative gap that
  heal. Default font fixture is `HarmonyOS_Sans_SC_Regular.ttf`; a user-open `.ttf/.ttc` is supported
  by the core entry point.
- **B — Session/3MF volume lifecycle.** Add a new text volume to the plater session in object /
  part / negative / modifier mode, replace/delete text volume on empty close, keep
  `fix_3mf_tr`/transform semantics, and save/load metadata plus mesh through existing XML paths.
  Tests: same probe mesh through project save/reload/slice and native vs Ares 3MF.
- **C — Browser Emboss dialog with live preview and undo.** Add the Text window, shipped font +
  file picker, all fields and immediate/debounced re-emboss, missing-font warning and replacement,
  operation radio, snapshot names, and browser E2E comparing saved mesh/slice/G-code with the
  original probe.
- **D — SVG.** Port NSVG parse/flatten/fill/stroke/heal, SVG file picker/change/save-as, SVG window
  fields (size/lock ratio/depth/use surface/distance/rotation/mirror/operation), and probe tests
  for fill, stroke, dash, transforms, error shapes.
- **E — Use surface and text along a curve (per-glyph).** Port `CutSurface.cpp` (`cut_surface`,
  `cut2model`) and `EmbossJob` projection/per-glyph paths (`TextLinesModel`, `create_mesh_per_glyph`,
  `sample_slice`, `create_projection_for_cut`), with `use_surface` and per-glyph checkbox enabled;
  probe against the original for flat, curved, rotated and non-uniformly scaled surfaces.

## 5. Slice A implementation notes (as built)

Files: `crates/ares-core/src/emboss/{mod,font,shape,heal,mesh}.rs` plus
`emboss/font/outline.rs`, parity test
`crates/ares-cli/tests/orca_parity/emboss_text.rs` (+ `emboss_text/cases.rs`), probe
`tools/chain-probe/emboss-text.cpp` + `.nix`, fixture
`tests/parity/emboss/texgyreheros-regular.otf`. The fixture is TeX Gyre Heros Regular,
version 2.004 (internal `Version 2.004; PS 2.004`), copyright 2006, 2009 B. Jackowski and
J.M. Nowacki / GUST e-foundry, distributed in `gyre-fonts` 2.501 under the GUST Font License
(version 1.0, 22 June 2009); the licence text is in `tests/parity/emboss/GUST-FONT-LICENSE.txt`.

- Font tables/outlines/metrics use `ttf-parser 0.25.1`. For `glyf` faces its implied on-curve
  midpoints are `f32` halves (`(a+b)/2`); stb_truetype uses integer `(a+b)>>1` (floor). Flattening
  uses that floor for `glyf`; CFF cubic output is used directly. `stbtt__tesselate_curve` and
  `stbtt__tesselate_cubic` (including `n > 16`, float operation order) and `stbtt_FlattenCurves`
  are ported exactly; `flatness = ascent * 0.0125 / height`, clamped to `0.0125`.
- `polygons2model` triangulates with the shared CGAL-compatible CDT port in `geometry/cdt.rs`
  (`geometry/cdt/{constraint,insert,legalize,predicates,exact}.rs`, also used by `MeshRepair`)
  rather than the GLU boundary triangulator, because `Triangulation::triangulate`
  (`Triangulation.cpp:103-185`) is constrained Delaunay; boundary quads, front/back order, offset
  `-0.015` / `0.015 - depth` plus `from_surface` and scale match `EmbossJob.cpp:958-980`.
  Heal/union follows `Emboss.cpp` (`heal_polygons` clean/duplicate 3x3 union, `heal_expolygons`
  duplicate 3x3 subtraction, `union_with_delta` 50/10 for the baked shape), and geometry errors
  propagate as `EmbossError`.
- `EmbossFont` owns the font bytes and metrics loaded once and the glyph cache
  (`FontFileWithCache`); `text_shape` / `text_to_mesh` take `&mut EmbossFont`. The cache clears
  when height, char/line gap, boldness, skew or collection changes, and the selected face is
  parsed once per shape call instead of once per glyph.
- Probe coverage: Latin, Chinese, missing glyph, all nine alignments, positive/negative char and
  line gaps, boldness and skew, heal overlap, height 0.1 and 500, TTC collection 0/1 (built from
  two bundled TTFs without adding a fixture), OTF CFF, compound glyphs with `from_surface`.

Style angle and distance (`Style::angle`, `Style::distance`, `apply_transformation`,
`GLGizmoEmboss.cpp:369-372`) are panel fields and come with slice C (text panel) or slice D
(SVG), not slice B.

Deferred until after E (or explicitly out of scope in the first implementation): external font
enumeration beyond shipped + file picker, whole-file SVG preview texture/live font thumbnails,
dragging text along surface with `Keep up`, cut-surface CGAL if Ares's clipping path is not yet
equivalent (must be stated as a deferred parity gap), and legacy pre-2.5 `text_info` compatibility
beyond existing metadata parsing.

## 6. Slice E source table: per-glyph, from-surface and use-surface

| Feature | Window / entry | Upstream functions and lines | What it needs | What a saved project stores |
| --- | --- | --- | --- | --- |
| Per glyph (`FontProp::per_glyph`) | `GLGizmoEmboss.cpp:2888-2908` checkbox (`Per glyph`, tooltip `Set position and orientation per glyph.` / `Set global orientation for whole text.`, disabled for the only solid part unless already on); `GLGizmoEmboss.cpp:1190-1230` `init_text_lines`, `:437-452` `prepare_volumes_to_slice`; re-init on transform/text/align/rotation changes (`:1337-1338,1699-1704,1889-1890,2727-2728,2942-2943,2991-2992,3110-3111,3175-3176`) | `TextLines.cpp:240-325` `TextLinesModel::init` (line centers from `get_align_y_offset_in_mm` and line height; `slice_mesh` of every other `MODEL_PART` at each line center with `c_trafo_inv * volume->get_matrix()`; fallback slice at line center 0 when a line misses; `:154-197` `select_closest_contour` unions and takes the contour line closest to origin); `EmbossJob.cpp:841-864` `create_line_bounds`; `:866-955` `create_mesh_per_glyph` (sample glyph x along slice, angle from ±5 mm points, rotate around Y, translate sample and glyph centre, `polygons2model` per glyph); `:958-964` dispatch; `Emboss.cpp:1963-1983` `calculate_angle`/`calculate_angles`; `:1985-2030` `sample_slice`; `:1409-1433` `text2vshapes`; `:2070-2112` `align_shape`; `:1570-1575` shape scale | Glyph shapes and bounding boxes; text line height/ascent/align; **section contours of the object's other solid parts through each text line** (`TriangleMeshSlicer::slice_mesh`, no CGAL); 2D polygon union (`union_ex`) and nearest-line query (`AABBTreeLines`); line polygon sampling (`point_in_distance`); 3D rotation/translation and the same CDT/`polygons2model` as flat text; **no ray casts, no CGAL** | `<slic3rpe:text per_glyph="1">` in `Metadata/model_settings.config` (`bbs_3mf.cpp:464,9967-9968` write, `:10041-10042` read; `TextConfiguration.hpp:44-46,94,103`); the per-glyph mesh is stored as the ordinary volume mesh and the text configuration is saved; Ares `project/model_settings/parametric.rs` already reads/writes `per_glyph` |
| From surface (`distance`) | `GLGizmoEmboss.cpp:3028-3079` slider (`From surface`, tooltip `Distance of the center of the text to the model surface.`, `%.2f mm` / `%.3f in`, limits `-2*depth..2*depth`, reset button, disabled when `use_surface` or only solid part); `:3516` `base.from_surface = style.distance`; `:3065-3068` per-glyph calls `process(false)` while flat calls `do_local_z_move`; slider release snapshot `Text move` (`:3072-3077`) | `EmbossJob.cpp:902-906` adds `from_surface` to per-glyph `surface_offset`; `:973-977` adds it to the flat orthographic offset; `SurfaceDrag.cpp:198-257` `calc_distance` (ray from volume origin along `-Z` to nearest non-self model part; min squared distance `1e-4`, max `max((2*bbox.z)^2, 10)`, sign from dot with direction, returns `std::nullopt` when tiny/far); `SurfaceDrag.cpp:438-448` `do_local_z_move` (flat: local Z translation of the volume transform); `GLGizmoEmboss.cpp:1304` recomputes `style_.distance = calc_distance(...)` when the window opens | Flat: ray cast/nearest hit between the text volume origin and other solid parts, or simply the Z offset in the mesh; Per-glyph: same ray-cast distance is fed to each glyph's `surface_offset`; no CGAL; `from_surface` needs the object's solid part meshes/transforms (for ray casting) and the text volume world transform | **No dedicated 3MF attribute** (`TextConfiguration.hpp` and `EmbossShape.hpp` have no distance field): for flat text the slider moves the volume in Z, so the offset is stored in the volume/instance transform (`do_local_z_move`); for per-glyph the offset is baked into the mesh vertices; the saved mesh and transform are authoritative, and on open the window recomputes the distance by ray cast (`GLGizmoEmboss.cpp:1304`; `SurfaceDrag.cpp:198-257`) |
| Use surface (`EmbossProjection::use_surface`) | `GLGizmoEmboss.cpp:2872-2886` checkbox (`Use surface`, disabled for only solid part unless already on; enabling resets `distance`); `:2030-2113` model type changes re-run `process()` when transitioning part/negative; `GLGizmoEmboss.cpp:1350-1395` passes `base.from_surface` and `is_outside`; `GLGizmoEmboss.cpp:3497-3516`; surface drag/placement `SurfaceDrag.cpp:100-137,140-196,508-601,604-665,667-712`; `GLGizmoEmboss.cpp:3028-3079` distance disabled while surface | `EmbossJob.cpp:676-702` `start_update_volume` (`create_volume_sources` `:592-598`, `create_sources` `:1407-1421` only `MODEL_PART` sources, `calc_surface_offset` when first enabling surface); `:1218-1321` `create_emboss_projection`/`cut_surface_to_its`; `:1322-1396` `cut_per_glyph_surface` / `cut_surface`; `:1196-1216` `create_projection_for_cut`; `CutSurface.cpp:559-650` `cut_surface`; `:653-731` `cut2model`; `:855-903` `its_mask`/`its_cut_AoI`; `:2592-2640` `clip_cut`; `:3573-3660` `patch2cut`/`merge_patches`; `:1456` `CGAL::Polygon_mesh_processing::corefine`; `:2606-2607` `does_self_intersect`; `:2805-2808` CGAL AABB tree; `:1385-1393` `CGAL::orientation`; `SurfaceDrag.cpp:140-196` `calc_surface_offset`, `:198-257` `calc_distance`, `:604-665` `get_volume_transformation`, `:667-712` `dragging` | **CGAL operations**: `EpicKernel` / `CGAL::Surface_mesh` (`CutSurface.cpp:105-113`), `to_cgal` (`:118-230`), `corefine` of the extruded shape mesh with each source model (`:1456`), `clip` of a cut patch by other volumes (`:2592-2640`), self-intersection checks (`:2606-2607`), AABB-tree nearest/ray queries (`:2805-2808`), orientation tests (`:1385-1393`), patch difference (`diff_models`), distance/selection (`calc_distances`, `choose_best_distance`, `select_patches`), `patch2cut`/`merge_patches` and `cut2model`; source model part meshes + transforms; `SurfaceDrag` ray casts for placing/dragging on the surface; `use_surface` cannot be applied to a new object (`EmbossJob.cpp:333-338` clears it) or to the only solid part (`:676-678`) | **W37 `geometry/mesh_boolean` (`w37/todo734-mesh-boolean-1230`) supplies only closed-solid booleans** via `manifold-rust` (`boolean_pair`/`evaluate`, `ARD-0142:239-254`); `CutSurface` is an **open-surface corefinement / clip / patch-classification** problem, so the wrapper cannot supply it directly. W37's planned `geometry/corefinement` slice (shared exact predicates/retriangulation) is the intended base for `CutSurface`; `use_surface` code waits for that. `its_cut_AoI`/`its_mask` and `cut2model` are non-CGAL and could be ported separately | `<slic3rpe:shape use_surface="1">` in `Metadata/model_settings.config` (`EmbossShape.hpp:21-34`; `bbs_3mf.cpp:483,10173-10174` write, `:10195-10197` read; Ares `parametric.rs` reads/writes it); the resulting cut-surface mesh is saved as the ordinary volume mesh; `depth`, `scale`, `transform` and the text/SVG metadata are saved as usual. `from_surface`/`use_surface` UI flags are not separate 3MF attributes beyond `use_surface` |
