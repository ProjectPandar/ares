import * as THREE from "three";
import type { ZoomTarget } from "./camera";
import { zoomToBox } from "./camera";

export function cameraTurn(camera: THREE.PerspectiveCamera): readonly number[] {
  camera.updateMatrixWorld();
  const e = camera.matrixWorldInverse.elements;
  return [e[0], e[1], e[2], e[4], e[5], e[6], e[8], e[9], e[10]];
}

/** GLCanvas3D::zoom_to_volumes / zoom_to_plate / zoom_to_bed through the camera helper. */
export function zoomViewport(
  camera: THREE.PerspectiveCamera,
  target: THREE.Vector3,
  mode: ZoomTarget,
  models: THREE.Object3D,
  toolpaths: { boundingBox(): THREE.Box3 | null },
  bedPolygon: readonly (readonly [number, number])[],
  plateOrigins: readonly (readonly [number, number])[],
  origin: readonly [number, number],
) {
  const box = new THREE.Box3();
  if (mode === "objects") {
    box.setFromObject(models);
    const toolpathBox = toolpaths.boundingBox();
    if (toolpathBox) box.union(toolpathBox);
  } else {
    const origins = mode === "plates" ? plateOrigins : [origin];
    for (const [ox, oy] of origins) {
      for (const [x, y] of bedPolygon) box.expandByPoint(new THREE.Vector3(x + ox, y + oy, 0));
    }
  }
  const center = zoomToBox(camera, box, mode);
  if (!center) return;
  target.copy(center);
}
