import * as THREE from "three";
import type { BedShape } from "./bedShape";

/** Projected empty-bed corners of every plate for browser tests; rewritten only when camera/plates change. */
export class PlatePickProbe {
  #key = "";

  update(
    container: HTMLElement,
    camera: THREE.PerspectiveCamera,
    shape: BedShape,
    origins: readonly (readonly [number, number])[],
  ) {
    const width = container.clientWidth;
    const height = container.clientHeight;
    camera.updateMatrixWorld();
    const key = `${width}x${height}:${camera.matrixWorld.elements.join(",")}:${JSON.stringify(shape.polygon)}:${JSON.stringify(origins)}`;
    if (key === this.#key) return;
    this.#key = key;
    const xs = shape.polygon.map(([x]) => x);
    const ys = shape.polygon.map(([, y]) => y);
    const inset = 0.05 * Math.min(Math.max(...xs) - Math.min(...xs), Math.max(...ys) - Math.min(...ys));
    const x = Math.min(...xs) + inset;
    const y = Math.min(...ys) + inset;
    const picks = origins.map(([ox, oy]) => {
      const projected = new THREE.Vector3(x + ox, y + oy, 0).project(camera);
      return [Math.round(((projected.x + 1) / 2) * width), Math.round(((1 - projected.y) / 2) * height)];
    });
    container.dataset.platePicks = JSON.stringify(picks);
  }
}
