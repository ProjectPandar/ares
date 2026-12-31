import type * as THREE from "three";

export function cameraTurn(camera: THREE.PerspectiveCamera): readonly number[] {
  camera.updateMatrixWorld();
  const e = camera.matrixWorldInverse.elements;
  return [e[0], e[1], e[2], e[4], e[5], e[6], e[8], e[9], e[10]];
}
