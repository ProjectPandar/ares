# Square Prism Plugs in the framed TypeScript API

On `a9237ac553`, the runtime accepts Square Prism Plugs in a framed connector list, but `CutOrientedEntry` omits `"square"` for the Prism style. Add `"square"` to that declaration so a typed `PlaterSession.cut` call can pass Square and Triangle Prism Plugs in the same list.

## Verification

Add a typed call with the ordered Square and Triangle entries to the package consumer fixture. The existing web typecheck must reject that call before the declaration change and accept it afterward. Include the Hexagon and Triangle list as a passing typed control.

Use `cut-frustum.3mf` with a +12° Y rotation about `[135.5, 136, 5]` mm. Project the Plug centers from `[136.75, 133]` and `[136.75, 139]` mm onto the cut plane. Both Plugs use 1.5 mm radius and depth, 0.25 mm radial tolerance, 0.5 mm depth tolerance, and zero spin. The browser control replaces the first Plug's shape with Hexagon at the same pose.

Compare both lists with pinned OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) in the official and seeded lanes. Verify two halves with three volumes each, ordered negative tools above and positive Plugs below, cut-family metadata through readback, and both isolated whole normalized G-code streams. Both browser cases pass before and after the declaration change.
