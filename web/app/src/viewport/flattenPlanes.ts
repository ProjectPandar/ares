import type { LayOnFacePlane } from "@ares-slicer/wasm";
import * as THREE from "three";
import { disposeTree } from "./dispose";

function roundPolygon(points: THREE.Vector3[], iterations: number, aggressivity: number) {
  const count = points.length;
  const output = Array<THREE.Vector3 | undefined>(2 * iterations * count);
  const neighbors: [number, number][] = [];
  for (let index = 0; index < count; index++) {
    output[index * 2 * iterations] = points[index].clone();
    neighbors.push([
      index * 2 * iterations - iterations < 0
        ? (count - 1) * 2 * iterations + iterations
        : index * 2 * iterations - iterations,
      index * 2 * iterations + iterations,
    ]);
  }
  for (let iteration = 0; iteration < iterations; iteration++) {
    for (let index = 0; index < count; index++) {
      if (iteration === 0) {
        output[index * 2 * iterations + iterations] = points[index]
          .clone()
          .add(points[index === count - 1 ? 0 : index + 1])
          .multiplyScalar(0.5);
      } else {
        const ratio = 0.2 + (0.3 / (iterations - 1)) * iteration;
        const [first, second] = neighbors[index];
        output[first] = output[index * 2 * iterations]!.clone()
          .multiplyScalar(ratio)
          .add(output[first - 1]!.clone().multiplyScalar(1 - ratio));
        output[second] = output[index * 2 * iterations]!.clone()
          .multiplyScalar(ratio)
          .add(output[second + 1]!.clone().multiplyScalar(1 - ratio));
      }
    }
    for (let index = 0; index < count; index++) {
      const [first, second] = neighbors[index];
      output[index * 2 * iterations] = output[index * 2 * iterations]!.clone()
        .multiplyScalar(1 - aggressivity)
        .add(
          output[first]!.clone()
            .add(output[second]!)
            .multiplyScalar(0.5 * aggressivity),
        );
    }
    for (const neighbor of neighbors) {
      neighbor[0]++;
      neighbor[1]--;
    }
  }
  return output as THREE.Vector3[];
}

/** The native flatten gizmo's candidate overlays and pointer picking. */
export class FlattenPlanes {
  #group: THREE.Group | null = null;
  #planes: LayOnFacePlane[] = [];
  #pick?: (plane: LayOnFacePlane) => void;
  #hover = -1;
  constructor(
    private readonly scene: THREE.Scene,
    private readonly camera: THREE.Camera,
    private readonly render: () => void,
  ) {}

  set(planes: readonly LayOnFacePlane[], instanceMatrix: readonly number[], pick?: (plane: LayOnFacePlane) => void) {
    this.clear();
    this.#planes = [...planes].slice(0, 254);
    this.#pick = pick;
    if (!pick || !this.#planes.length) return;
    const instance = new THREE.Matrix4().fromArray([...instanceMatrix]);
    const group = new THREE.Group();
    for (const [index, plane] of planes.entries()) group.add(this.buildPlane(index, plane, instance));
    this.#group = group;
    this.scene.add(group);
    group.updateMatrixWorld(true);
    this.materials();
    this.render();
  }

  attach(canvas: HTMLCanvasElement, signal: AbortSignal) {
    let down: [number, number] | null = null;
    const releasePointer = (pointerId: number) => {
      if (canvas.hasPointerCapture(pointerId)) canvas.releasePointerCapture(pointerId);
    };
    canvas.addEventListener(
      "pointerdown",
      (event) => {
        down = [event.clientX, event.clientY];
        canvas.setPointerCapture(event.pointerId);
      },
      { signal },
    );
    canvas.addEventListener(
      "pointermove",
      (event) => {
        const hit = this.hit(canvas, event);
        const hover = hit?.object.userData.flattenIndex ?? -1;
        if (hover === this.#hover) return;
        this.#hover = hover;
        this.materials();
        this.render();
      },
      { signal },
    );
    canvas.addEventListener(
      "pointerup",
      (event) => {
        const start = down;
        down = null;
        releasePointer(event.pointerId);
        if (!start || event.button !== 0 || Math.hypot(event.clientX - start[0], event.clientY - start[1]) > 4) return;
        const hit = this.hit(canvas, event);
        if (hit) this.#pick?.(this.#planes[hit.object.userData.flattenIndex as number]);
      },
      { signal },
    );
    canvas.addEventListener(
      "pointercancel",
      (event) => {
        down = null;
        releasePointer(event.pointerId);
      },
      { signal },
    );
  }

  dispose() {
    this.clear();
  }

  private clear() {
    if (this.#group) {
      this.scene.remove(this.#group);
      disposeTree(this.#group);
    }
    this.#group = null;
    this.#planes = [];
    this.#pick = undefined;
    this.#hover = -1;
  }

  private buildPlane(index: number, plane: LayOnFacePlane, instance: THREE.Matrix4) {
    const frame = new THREE.Matrix4().fromArray([...plane.toPlaneFrame]).invert();
    const points = Array.from(
      { length: plane.outline.length / 3 },
      (_, point) =>
        new THREE.Vector3(plane.outline[point * 3], plane.outline[point * 3 + 1], plane.outline[point * 3 + 2]),
    );
    const center = points.reduce((sum, point) => sum.add(point), new THREE.Vector3()).multiplyScalar(1 / points.length);
    points.forEach((point) => point.lerp(center, 0.1));
    const rounded = roundPolygon(points, 10, 0.2);
    const vertices = rounded.flatMap((point) => {
      point.z += 0.1;
      point.applyMatrix4(frame).applyMatrix4(instance);
      return point.toArray();
    });
    const indices = Array.from({ length: rounded.length - 2 }, (_, fan) => [0, fan + 1, fan + 2]).flat();
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.Float32BufferAttribute(vertices, 3));
    geometry.setIndex(indices);
    const mesh = new THREE.Mesh(
      geometry,
      new THREE.MeshBasicMaterial({ color: 0x3ca8ff, transparent: true, opacity: 0.35, side: THREE.DoubleSide }),
    );
    mesh.userData.flattenIndex = index;
    mesh.renderOrder = 2;
    return mesh;
  }

  private materials() {
    this.#group?.children.forEach((child, index) => {
      const material = (child as THREE.Mesh).material as THREE.MeshBasicMaterial;
      material.color.set(index === this.#hover ? 0xffa040 : 0x3ca8ff);
    });
  }

  hit(canvas: HTMLCanvasElement, event: PointerEvent) {
    if (!this.#group || !this.#pick) return undefined;
    const rect = canvas.getBoundingClientRect();
    const pointer = new THREE.Vector2(
      ((event.clientX - rect.left) / rect.width) * 2 - 1,
      -((event.clientY - rect.top) / rect.height) * 2 + 1,
    );
    const raycaster = new THREE.Raycaster();
    raycaster.setFromCamera(pointer, this.camera);
    return raycaster.intersectObject(this.#group, true)[0];
  }
}
