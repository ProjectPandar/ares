# Rotate a centered Dovetail cut about Z

The Cut gizmo's Z grabber rotates the frame about the cut center (`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:1765–1805`). OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` passes that rotation and the cut matrix to `Cut::perform_with_groove` (`GLGizmoCut.cpp:3634–3637`). The public Cut frame admits proper orthonormal rotations that preserve positive Z. The identity frame is the zero-yaw case. The GUI snap increments are witness inputs. The API accepts any valid Z rotation that passes groove admission.

## Geometry and placement

Apply the supplied frame to the four groove admission lines. Express subcut offsets in the yawed frame and compose the frame rotation with each local shoulder, flap, and trim rotation in Native order (`src/libslic3r/CutUtils.cpp:634–647,685–731`). Preserve the intermediate mesh transforms and centering used by the existing count-one cutter. Apply Native's inverse cut rotation to the upper instance for Place on Cut. Keep Orientation uses the existing lower instance placement. Native sets those instance transforms before merging the centered solids (`CutUtils.cpp:217–253,267–288,440–463,768–771`).

The slice covers one centered groove on one ordinary solid with one instance. The six geometry fields retain their existing ranges and admission checks. The two output members stay on the source plate, upper `_A` followed by lower `_B`, with a shared cut identity, checksum 2, and zero connectors. Tilt, off-center XY, multiple grooves, gap, alternate placements, connectors, painted and multi-solid inputs, and preview interaction are deferred.

## Verification

On `cut-frustum.3mf` at `[135.5, 136, 5]` mm, use depth 1 mm, width 4 mm, flap angle 60°, groove angle 0°, and 0.1 mm depth and width tolerances. The initial depth and width were measured at GUI inverse zoom `1/16`. The pinned headless adapter exercises admission and cut dispatch. The identity control and coarse snap yaws 45°, 90°, and 135° each admitted, authored, reopened, and sliced in both Native lanes. All eight complete normalized member streams matched across lanes. Each nonzero yaw changed both member streams relative to identity.

Check each authored member's live and reopened indexed geometry, build and volume transforms, source plate, and cut identity against Native. Compare complete normalized upper and lower G-code after aligned archive round trips, and replay the Native-authored yaw archives. Confirm that a centered frame tilted about X still rejects without changing the scene or saved project bytes.
