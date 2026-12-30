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

### SVG (GLGizmoSVG.cpp)

| Field / action | Upstream lines | Default | Limits / UI | Effect on the volume |
| --- | --- | --- | --- | --- |
| Add SVG part / negative / modifier; Edit SVG | `GUI_Factories.cpp:397-401,766,786-787,1665-1667` | — | part, negative, modifier; opens SVG | picks an `.svg` file (`GLGizmoSVG.cpp:2246-2317`); rejects missing file, non-`.svg`, unparsable SVG, or no path (`:2260-2291`) |
| File name / Change file / Save as SVG | `GLGizmoSVG.cpp:1462-1666` | filename from SVG | file must end `.svg`; Save As writes current bytes and clears `path_in_3mf` (`:1604-1633`) | Change file re-parses, regenerates shapes and re-embosses; Save As updates only the source path/bytes |
| Depth | `GLGizmoSVG.cpp:1668-1705`; `:107,2249` | 10 mm (`select_shape`) | 0.01..1e4 mm (`:107`), input step 1 / 10 (`:1677`) | changes extrusion depth; re-embosses |
| Size (width × height) | `GLGizmoSVG.cpp:1707-1853`; `:108-111` | SVG bounding box × `shape.scale` (no anisotropy until edited) | 0.01..1e4 mm (`:108`); locked-ratio slider UI 5..100 mm / 0.1..4 in (`:109-110`); ratio guard 1e-5..1e4, reject <1e-4 (`:1729-1740`); lock ratio `m_keep_ratio=true` (`GLGizmoSVG.hpp:177`) | scales the volume and regenerates curve tessellation at the new scale (`:1825-1852`, `get_tessellation_tolerance`) |
| Use surface | `GLGizmoSVG.cpp:1855-1868`; `EmbossShape.hpp:27` | false | disabled for the only solid part; once true can be unchecked | runs surface cut and re-embosses |
| From surface (distance) | `GLGizmoSVG.cpp:1870-1923` | absent = 0 mm | ±2·depth mm (`:1877-1878`), disabled Use surface or only part | translates volume (`SVG move` snapshot) |
| Rotation | `GLGizmoSVG.cpp:1925-1988`; `:113` | absent = 0° | -180..180° (`:113`) | rotates volume around emboss Z (`SVG rotate` snapshot); surface re-embosses |
| Mirror X / Y | `GLGizmoSVG.cpp:1989-2028` | — | two buttons | mirrors volume (`Set Mirror` snapshot); surface re-embosses |
| Keep up | `GLGizmoSVG.cpp:1970-1988`; `GLGizmoSVG.hpp:174` | true | lock/unlock | affects face-camera/surface drag orientation |
| Face the camera | `GLGizmoSVG.cpp:1402-1409` | — | button | reorients volume (transform only) |
| Operation (Join / Cut / Modifier) | `GLGizmoSVG.cpp:2030-2113` | existing `ModelVolumeType` | same rules as text; snapshot `Change SVG Type` | changes volume type immediately; re-embosses on part/negative transition |

Both windows show warnings/errors: unknown font (`GLGizmoEmboss.cpp:1308-1325,3306-3355`),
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
