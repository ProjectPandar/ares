# Seam and Paint-on Fuzzy Skin

Seam painting (`GLGizmoSeam.cpp`, `.hpp`) and Paint-on fuzzy skin
(`GLGizmoFuzzySkin.cpp`, `.hpp`) use the same `TriangleSelector` brush engine and
typed paint channels as Support Painting (v2.5.5 `3c88cf76`, `GLGizmoPainterBase`).
Each channel keeps one live selector per model part while the tool is open
(`beginPaintTool` / `releasePaint` / `closePaintTool`); one stroke is one
snapshot and leaving the tool collapses the action row to one undo step through
`leaveGizmo` (`UndoRedo.cpp:983-1007`, `GLGizmoSeam.hpp:48-52`,
`GLGizmoFuzzySkin.hpp:53-55`).

- **Seam painting** (`P`): tools Circle and Sphere only; brush size 0.05..8.0
  (Seam overrides `CursorRadiusMin`, `GLGizmoSeam.hpp:66-74`), Ctrl+wheel 0.2,
  Vertical drag constraint. Left writes state 1 (`Enforce seam`), right state 2
  (`Block seam`), Shift writes state 0 (`Remove selection`); Erase all is enabled
  by `is_seam_painted()` and records `Reset selection`. No slope, overhang filter,
  Fill or Gap Fill.
- **Paint-on fuzzy skin** (`H`): tools Circle, Sphere, Triangle and Fill (smart
  fill angle 0..90); Circle/Sphere brush size 0.4..8.0, Ctrl+wheel 0.2. Left
  paints state 1 (`Add fuzzy skin`); right paints state 0 and Shift paints state
  0 (`Remove fuzzy skin`); the snapshot name checks Shift, so an unshifted right
  click records `Add fuzzy skin` (`GLGizmoFuzzySkin.hpp:37`,
  `GLGizmoFuzzySkin.cpp:404-422`). Loaded states above 1 reset to 0 through the
  channel's max state (`GLGizmoFuzzySkin.cpp:387-391`). When the effective
  `fuzzy_skin` is `disabled_fuzzy`, the panel warns and the link
  `Enable painted fuzzy skin for this object` writes the object override
  `fuzzy_skin = none` (`GLGizmoFuzzySkin.cpp:321-355`). Erase all records
  `Reset selection`. No Vertical/Horizontal, overhang filter, Gap Fill or slope.

The panels keep their tool, radius, angle and check box values in the tool
stores across object changes and reopening. The overlay colours seam state 1/2
and fuzzy state 1 with the shared enforcer/blocker paints; only the active tool's
channel draws its leaves, and only Color's leaves keep the filament palette.
The shared `tools/chain-probe/triangle-paint.nix` recipe now imports
`tools/chain-probe/expat.nix` and `common.nix` from `2a6e89b312`, so every probe
uses the same pinned Expat 2.10.0.
