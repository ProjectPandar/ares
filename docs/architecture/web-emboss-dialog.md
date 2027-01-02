# Browser text emboss dialog (slice C)

This slice exposes slice A's `EmbossFont`/shape pipeline and slice B's plater text-volume
operations in the browser worker and adds the Emboss window reachable from the Prepare toolbar
(`Emboss`, shortcut `T`, `GLGizmoEmboss`).

## Fonts

- The six upstream font files and their licence (`OFL.txt`) are copied from
  `OrcaSlicer/resources/fonts` into git-ignored `web/app/public/fonts/` at build time by
  `web/app/scripts/pack-emboss-fonts.mjs` (the same rule as the OpenSCAD libraries, with
  `ORCA_SLICER_DIR` support). `resources/fonts` is in the sparse checkout used by CI. Fonts are
  fetched lazily via `import.meta.env.BASE_URL` when a project or the window needs them; nothing
  is compiled into the WASM engine.
- A project's `font_descriptor` stores only the descriptor/path, never font bytes. A user-opened
  `.ttf/.ttc/.otf` is read into IndexedDB (`ares-emboss-fonts` store) under its file name and
  registered once into the worker session (`PlaterSession.registerTextFont`); saved 3MF files
  contain no font files. A failed IndexedDB write reports
  `Font "<name>" could not be stored in this browser.` in the window.
- The 3MF text metadata carries the face name table values (`faceName`, `family`, `style`,
  `weight`; `WxFontUtils::update_property`) so text saved here opens in OrcaSlicer without the
  unknown-font warning. Resolution tries the shipped file name / path, the exact IndexedDB key,
  the file name from a full path descriptor, then a face-name-and-weight match among shipped and
  stored fonts, so projects made on another machine find the bundled face too.
- A project descriptor whose font cannot be resolved keeps the saved mesh and metadata and shows
  the original sentence (`Can't load exactly same font ("…"). Application selected a similar one
  ("…"). You have to specify font for enable edit text.`). Fields are disabled; the `Apply`
  button beside the font list re-enables editing with the chosen or newly added font. The next
  edit re-embosses with it (`GLGizmoEmboss.cpp:1260-1325,3306-3355`).

## Opening, editing and closing

- `T` and the toolbar button open the window the way `GLGizmoEmboss::on_shortcut_key`
  (`:395-409`) does: no selection creates a text object; a selected object without a text
  volume gets a text part on it; a selected text volume opens for editing; a cut object does
  nothing. The old pre-first-edit operation radios are gone.
- The window (`EmbossPanel.tsx`, with state in `useEmbossEditor.ts`, font row in
  `EmbossFontRow.tsx`, advanced/alignment/number fields in `EmbossFields.tsx`) shows:
  Text, font picker, `Add font…`, Bold/Italic, `Apply`, Height, Depth, `Advanced` (closed at
  first): Char gap, Line gap, Boldness, Skew ratio, six alignment buttons (Left/Center/Right,
  Top/Middle/Bottom), Collection when the face has several faces; below are the `Operation`
  row (Join/Cut/Modifier, Modifier only outside Simple mode, hidden when the volume is the only
  solid part), `Reset` and `Done`.
- Fields stay enabled while updates run. One update is in flight; the newest settings wait and
  run after it (the original cancels the old job, `m_job_cancel`). Text edits debounce 180 ms.
  Number fields commit on Enter or blur, clamp to the original limits (height 0.1..1000, depth
  0.01..10000, gaps whole numbers -20000..20000, boldness -5e5..5e5, skew -100..100), and an
  empty field keeps the previous value instead of sending zero. Line gap is enabled only with
  more than one line. Bold/italic switch to another face of the family when available, else set
  boldness 20 / skew 0.2 and toggle back off. Reset restores all options except text and
  operation, and is disabled when nothing differs.
- `Done` only closes (`reset_all_gizmos`); empty/whitespace text then keeps the volume with its
  last mesh (`GLGizmoEmboss.cpp:1443-1461,1487`). `T`, Esc, another gizmo, Preview and slicing
  first finish the pending edit and then close the same way. Clicking elsewhere in the 3D view
  (`on_mouse_change_selection`, `:656-741`) closes and deletes an empty text volume, or its sole
  object when it has no other parts (`:1468-1487`).
- The Operation row changes the existing text volume in place (`draw_model_type`,
  `:2030-2112`): snapshot `Change Text Type`, `setTextVolumeType`, volume order sorted, and a
  new mesh when changing from/to a part; the window stays open on the same volume.
- Menus match `GUI_Factories.cpp`: Object menu `Add Part` / `Add Negative Part` / `Add Modifier`
  > `Text` (`:639,782`), `Edit text` on a text volume (`:1583-1625`), and the empty-bed default
  menu `Text`.

## Wire API

- Core: `crates/ares-core/src/emboss/font.rs` adds face metadata (`FontFaceMetadata`) and
  missing-glyph lookup; `project/domain/text.rs` adds `set_text_volume_type`;
  `plater/emboss_text.rs` exposes `text_font_metadata`, `text_font_missing_glyphs`,
  `set_text_volume_type`.
- WASM: `crates/ares-wasm/src/plater/emboss_text.rs` exports `registerTextFont`,
  `addTextObject`, `addTextVolume`, `updateTextVolume`, `setTextVolumeType`,
  `textFontMetadata`, `textFontMissingGlyphs`, `textVolumeSettings`.
- Worker: `PlaterEdit` operations `registerTextFont` (bytes transferred to the worker),
  `addTextObject`, `addTextVolume`, `updateTextVolume`, `setTextVolumeType`, `closeTextVolume`,
  plus `platerTextVolumeSettings`, `platerTextFontMetadata` and `platerTextMissingGlyphs`
  requests. `embossFonts.ts`/`embossText.ts` own font resolution, snapshots and edits;
  `embossController.ts` connects the open window to picking, `Done`/gizmo changes, Preview and
  slicing.
- Browser E2E (`web/e2e/embossText.spec.ts`, 12 tests): typing focus and flush, number fields
  and limits, immediate opening and Operation changes, cut-object refusal, Done vs empty-bed
  deletion, advanced fields/alignment/bold/italic/Reset, menus, face-name save/open with same
  mesh, unknown-font Apply with no embedded bytes, stored user-font full-path lookup, storage
  failure, and slice parity with Native plus undo.
- Core: `normalize_volume_offsets` keeps `import_instances` and `mesh_preparation` in step when a
  single loaded volume's offset moves into the instance, so a session slice after deleting a
  volume on a source-offset mesh stays at the saved world position
  (`plater_emboss_followup.rs` covers the negative-volume delete on `single.3mf`).
