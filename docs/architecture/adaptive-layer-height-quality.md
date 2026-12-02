# Quality / Speed controls for variable layer height

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) stores `m_adaptive_quality`
in `GLCanvas3D::LayersEditing` with a default of 0.5 (`GLCanvas3D.hpp:279,658`). The Adaptive
button dispatches that value (`GLCanvas3D.cpp:394–395`). The slider and adjacent `BBLDragFloat`
receive the same persistent float, which is clamped to 0–1 and displayed to two decimal places
(`GLCanvas3D.cpp:410–419`). `ImGuiWrapper.cpp:869–900` delegates to `BBLSliderFloat`, which
disables slider text input (`deps_src/imgui/imgui_widgets.cpp:3984–3991`). The adjacent float
field delegates to `BBLDragScalar` and accepts text (`imgui_widgets.cpp:2987–2995,3066–3077`).

Keep Quality / Speed in the Prepare viewport and pass it to `LayerHeightPopup.tsx`. Retain the
range control and add an adjacent numeric input named Quality / Speed value. Both controls update
the same value for Adaptive. Commit a finite typed value on Enter or blur and clamp it to 0–1.
Restore the saved value for empty or invalid input. Display the saved value to two decimal places
in the numeric field and pass the committed value to the existing Plater operation on Adaptive.

## Verification

Use the synthetic dome to check the default, bounds, slider synchronization, and retention after
closing and reopening the editor. Changing the setting alone leaves the saved profile empty.
After entering 0.14 and reopening, apply Adaptive and save the complete profile. With the native
GUI archive supplied, compare the ordered profile to `dome-q014.3mf` at archive precision.
