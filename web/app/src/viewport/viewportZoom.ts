import * as THREE from "three";
import type { BedShape } from "./bedShape";
import { zoomToBox, type ZoomTarget } from "./camera";

/** GLCanvas3D::zoom_to_volumes / zoom_to_plate / zoom_to_bed. */
export function zoomViewport(
  camera: THREE.PerspectiveCamera,
  controls: { target: THREE.Vector3; update(): void },
  models: THREE.Object3D,
  toolpaths: { boundingBox(): THREE.Box3 | null },
  shape: BedShape,
  origins: readonly (readonly [number, number])[],
  origin: readonly [number, number],
  target: ZoomTarget,
) {
  const box = new THREE.Box3();
  if (target === "objects") {
    box.setFromObject(models);
    const toolpathBox = toolpaths.boundingBox();
    if (toolpathBox) box.union(toolpathBox);
  } else {
    for (const [ox, oy] of target === "plates" ? origins : [origin]) {
      for (const [x, y] of shape.polygon) box.expandByPoint(new THREE.Vector3(x + ox, y + oy, 0));
    }
  }
  const center = zoomToBox(camera, box, target);
  if (!center) return;
  controls.target.copy(center);
  controls.update();
}
