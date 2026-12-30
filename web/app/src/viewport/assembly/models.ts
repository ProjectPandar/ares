import type { Scene } from "@ares-slicer/wasm";
import * as THREE from "three";

export interface AssemblyPart {
  object: number;
  instance: number;
  volume: number;
  matrix: number[];
}

/**
 * Assemble view geometry (`GLCanvas3D.cpp:2936-2954, 3433-3456, 3508-3528`):
 * model parts at assembleTransform x volume matrix; modifiers/negative volumes are omitted.
 */
export class AssemblyModels {
  readonly group = new THREE.Group();
  #parts: AssemblyPart[] = [];

  constructor(scene3d: THREE.Scene) {
    this.group.name = "assembly-models";
    this.group.visible = false;
    scene3d.add(this.group);
  }

  parts(): AssemblyPart[] {
    return this.#parts;
  }

  set(scene: Scene | null): void {
    for (const child of [...this.group.children]) {
      this.group.remove(child);
      if (child instanceof THREE.Mesh) {
        (child.geometry as THREE.BufferGeometry).dispose();
        (child.material as THREE.Material).dispose();
      }
    }
    this.#parts = [];
    if (!scene) return;
    const materials = new Map<number, THREE.MeshBasicMaterial>();
    const material = (filament: number) => {
      let item = materials.get(filament);
      if (!item) {
        item = new THREE.MeshBasicMaterial({
          color: new THREE.Color().setHSL((((filament * 0.37) % 1) + 1) % 1, 0.65, 0.55),
          side: THREE.DoubleSide,
        });
        materials.set(filament, item);
      }
      return item;
    };
    for (const [objectIndex, object] of scene.objects.entries()) {
      for (const [instanceIndex, instance] of object.instances.entries()) {
        const assemble = instance.assembleTransform ?? instance.matrix;
        for (const [volumeIndex, volume] of object.volumes.entries()) {
          if (volume.type !== "ModelPart") continue;
          const geometry = new THREE.BufferGeometry();
          const start = volume.vertexOffset * 3;
          geometry.setAttribute(
            "position",
            new THREE.BufferAttribute(scene.positions.subarray(start, start + volume.vertexCount * 3), 3),
          );
          geometry.setIndex(
            new THREE.BufferAttribute(
              scene.indices.subarray(volume.indexOffset, volume.indexOffset + volume.indexCount),
              1,
            ),
          );
          const mesh = new THREE.Mesh(geometry, material(volume.effectiveFilament));
          const instanceMatrix = new THREE.Matrix4().fromArray(assemble);
          const volumeMatrix = new THREE.Matrix4().fromArray(volume.matrix);
          mesh.matrixAutoUpdate = false;
          mesh.matrix.multiplyMatrices(instanceMatrix, volumeMatrix);
          mesh.userData.assemble = { object: objectIndex, instance: instanceIndex, volume: volumeIndex };
          const origin = new THREE.Vector3(0, 0, 0).applyMatrix4(mesh.matrix);
          this.#parts.push({
            object: objectIndex,
            instance: instanceIndex,
            volume: volumeIndex,
            matrix: mesh.matrix.toArray(),
          });
          mesh.userData.assembleOrigin = origin.toArray();
          this.group.add(mesh);
        }
      }
    }
    this.group.updateMatrixWorld(true);
  }

  setVisible(visible: boolean): void {
    this.group.visible = visible;
  }
}
