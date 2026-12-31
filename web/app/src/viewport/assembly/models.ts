import type { Scene } from "@ares-slicer/wasm";
import * as THREE from "three";

export interface AssemblyPart {
  object: number;
  instance: number;
  volume: number;
  matrix: number[];
}

/**
 * Assemble view matrices (`GLCanvas3D.cpp:3433-3456, 3508-3528`): the normal
 * model meshes and materials are kept; every ModelPart takes
 * assembleTransform x volume matrix and other volume types are hidden.
 */
export function applyAssemble(models: THREE.Group, scene: Scene | null, enabled: boolean, ratio = 1): AssemblyPart[] {
  const parts: AssemblyPart[] = [];
  if (!scene || !enabled) return parts;
  let groupIndex = 0;
  for (const [objectIndex, object] of scene.objects.entries()) {
    for (const [instanceIndex, instance] of object.instances.entries()) {
      const group = models.children[groupIndex++];
      if (!(group instanceof THREE.Group)) continue;
      const assemble = instance.assembleTransform ?? instance.matrix;
      group.matrix.fromArray(assemble);
      for (const [volumeIndex, volume] of object.volumes.entries()) {
        const mesh = group.children[volumeIndex];
        if (!(mesh instanceof THREE.Mesh)) continue;
        mesh.visible = volume.type === "ModelPart";
        if (volume.type === "ModelPart") {
          const instanceMatrix = new THREE.Matrix4().fromArray(assemble);
          const volumeMatrix = new THREE.Matrix4().fromArray(volume.matrix);
          const offset = instance.assembleOffset ?? [0, 0, 0];
          const vector = new THREE.Vector3(
            (offset[0] + volume.matrix[12]!) * (ratio - 1),
            (offset[1] + volume.matrix[13]!) * (ratio - 1),
            (offset[2] + volume.matrix[14]!) * (ratio - 1),
          );
          const exploded = volumeMatrix
            .clone()
            .multiply(new THREE.Matrix4().makeTranslation(vector.x, vector.y, vector.z));
          mesh.matrix.copy(exploded);
          const matrix = instanceMatrix.clone().multiply(exploded);
          parts.push({
            object: objectIndex,
            instance: instanceIndex,
            volume: volumeIndex,
            matrix: matrix.toArray(),
          });
        }
      }
    }
  }
  models.updateMatrixWorld(true);
  return parts;
}

/** Restores normal instance matrices and visibility after leaving the assembly view. */
export function restoreAssemble(models: THREE.Group, scene: Scene | null): void {
  if (!scene) return;
  let groupIndex = 0;
  for (const object of scene.objects) {
    for (const instance of object.instances) {
      const group = models.children[groupIndex++];
      if (!(group instanceof THREE.Group)) continue;
      group.matrix.fromArray(instance.matrix);
      for (const [volumeIndex, volume] of object.volumes.entries()) {
        const mesh = group.children[volumeIndex];
        if (mesh instanceof THREE.Mesh) {
          mesh.visible = true;
          mesh.matrix.fromArray(volume.matrix);
        }
      }
    }
  }
  models.updateMatrixWorld(true);
}
