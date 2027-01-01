# Web Color Painting panel order (TODO 790)

Reference: OrcaSlicer v2.5.5 `src/slic3r/GUI/Gizmos/GLGizmoMmuSegmentation.cpp:400-760`
(`render_input_window`). The same frame is shared by Support (`GLGizmoFdmSupports.cpp:205-491`),
Seam (`GLGizmoSeam.cpp:197-264`) and Fuzzy Skin (`GLGizmoFuzzySkin.cpp:200-355`); common rows are
marked with their panel names so the frame can be changed once.

| # | Original row (top to bottom) | Source lines | Shared with | What Ares has now |
|---|------------------------------|--------------|-------------|-------------------|
| 1 | Window frame: title bar, "Color Painting" heading, popup close | `GLGizmoMmuSegmentation.cpp:400-440` | Support, Seam, Fuzzy | `ColorPaintingPanel.tsx` `.popup.color-painting` with heading; shared `usePaintTool` and `colorPainting.css` |
| 2 | "Filaments" label | `:450` | Color only | `.paint-filaments` group has `aria-label="Filaments"` but no visible label |
| 3 | Filament swatches, 8 per line (`max_filament_items_per_line`), numbered buttons, selected outline, shortcut tooltip "Shortcut Key N" | `:452-466` | Color only | `identity.map` buttons, all in one flex row, no 8-per-line limit, no shortcut tooltip |
| 4 | "Remap filaments" tree node directly below the swatches; inside: used-filament source swatches, "To:" target swatches, Remap, Reset only while mapped | `:468-500`, `:1006-1096` | Color only | `<details aria-label="Remap filaments">` placed after tool/value rows and Erase all; `To:` popup implemented; Remap/Reset present |
| 5 | "Tool type" label | `:512` | Support, Seam, Fuzzy | `.paint-tools` group with `aria-label="Tool type"`; visible label exists on Support/Seam/Fuzzy, absent on Color |
| 6 | Tool icon row: Circle, Sphere, Triangle, Height Range, Fill, Gap Fill as 16px icon buttons, active border, tooltip, shortcut | `:514-554` | Support (4 tools), Seam (2), Fuzzy (4) | Text buttons (`Circle`, `Sphere`, `Triangle`, `Height Range`, `Fill`, `Gap Fill`), no icons, no tooltip/shortcut hints |
| 7 | Chosen tool value row: Circle/Sphere: "Brush size" slider + numeric drag; Fill: "Smart fill angle" slider + numeric drag + "Edge detection" checkbox; Height Range: "Height range" slider + numeric drag; Gap Fill: "Gap area" slider + numeric drag + Apply | `:560-663` | Support (brush size, smart fill angle, gap area), Seam (brush size), Fuzzy (brush size, smart fill angle) | Circle/Sphere slider only (no numeric drag); Fill has Edge detection first and Smart fill angle only while edge detection is on; Height Range slider only; Gap Fill slider + Apply |
| 8 | "Vertical" row and "Horizontal" row as two separate checkbox rows under Circle/Sphere and Triangle | `:576-582`, `:591-597` | Support (two rows), Seam (Vertical only), Fuzzy (none) | Both checkboxes rendered side by side in one `.paint-checks` row; triangle shows both; seam shows Vertical; fuzzy none |
| 9 | Separator | `:669` | Support, Seam, Fuzzy | No separator before bottom actions on Color |
| 10 | Help button (tooltip / shortcut dialog) | `:670-672` | Support, Seam, Fuzzy | Missing on all four panels |
| 11 | "Erase all" button, disabled while nothing is painted | `:674-683` | Support, Seam, Fuzzy | Present on Color, Support, Seam, Fuzzy; Color has it before Remap instead of in the bottom action row |
| 12 | Right-aligned "Done" button | `:691-695` | Support, Seam, Fuzzy | Present on Support, Seam, Fuzzy; missing on Color (header close only) |

## Order defects in Ares Color panel

Current order in `ColorPaintingPanel.tsx`: Filaments swatches → Tool type → tool value rows → Vertical/Horizontal
side by side → Erase all → Remap filaments. Original order: Filaments → Remap filaments → Tool type → tool value
row → Vertical row → Horizontal row → separator → Help → Erase all → Done (right).
