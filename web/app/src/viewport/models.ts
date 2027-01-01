import type { Scene, VolumeType } from "@ares-slicer/wasm";
import * as THREE from "three";
import type { FilamentSelection } from "../state/filamentAssignment";
import type { InstanceRef } from "./instanceDrag";
import type { PaintedVolumes } from "./paintedVolumes";

// GLVolume::render colours for non-part volumes (3DScene.cpp).
const VOLUME_STYLE: Record<Exclude<VolumeType, "ModelPart">, [number, number]> = {
  NegativeVolume: [0x606060, 0.45],
  ParameterModifier: [0xffff00, 0.25],
  SupportEnforcer: [0x4d80ff, 0.45],
  SupportBlocker: [0xff4d4d, 0.45],
};

const SELECTED = new THREE.Color(0xffa040);

/** A volume colour, blended towards the selection colour when its object is selected. */
const shade = (color: number, selected: boolean) =>
  selected ? new THREE.Color(color).lerp(SELECTED, 0.65) : new THREE.Color(color);

/**
 * The instance materials, one per volume type and selection state, built on first use and kept for the
 * context's life (`sharedGl`): the objects draw with the shader GLCanvas3D::_render_objects looks up by name
 * (GLCanvas3D.cpp:9677-9679), which GLShadersManager::init compiles once (GLShadersManager.cpp:22).
 */
export class ModelMaterials {
  readonly #materials = new Map<string, THREE.MeshStandardMaterial>();
  #filaments: number[] = [];
  #clippingPlanes: THREE.Plane[] = [];

  setClippingPlane(plane: THREE.Plane | null) {
    this.#clippingPlanes = plane ? [plane] : [];
    for (const material of this.#materials.values()) {
      material.clippingPlanes = this.#clippingPlanes;
      material.needsUpdate = true;
    }
  }

  get(type: VolumeType, selected: boolean, slot: number) {
    const color = this.#filaments[slot - 1] ?? this.#filaments[0] ?? 0x29b2a3;
    const [tint, opacity] = type === "ModelPart" ? [color, 1] : VOLUME_STYLE[type];
    const key = `${type}:${selected}:${type === "ModelPart" ? slot : 0}`;
    const kept = this.#materials.get(key);
    if (kept) {
      kept.color.copy(shade(tint, selected));
      return kept;
    }
    const material = new THREE.MeshStandardMaterial({
      opacity,
      transparent: opacity < 1,
      depthWrite: opacity === 1,
      flatShading: true,
      roughness: 0.75,
      metalness: 0.05,
      side: THREE.DoubleSide,
      clippingPlanes: this.#clippingPlanes,
    });
    material.color.copy(shade(tint, selected));
    this.#materials.set(key, material);
    return material;
  }

  setFilaments(colours: readonly string[]) {
    this.#filaments = colours.map((colour) => new THREE.Color(colour || "#29b2a3").getHex());
  }

  /** The display colour hex values in filament slot order. */
  filamentColors(): readonly number[] {
    return this.#filaments;
  }
}

/** One group per object instance, holding a mesh per volume. */
export function buildInstances(scene: Scene, materials: ModelMaterials): THREE.Group[] {
  const groups: THREE.Group[] = [];
  for (const [objectIndex, object] of scene.objects.entries()) {
    const geometries = object.volumes.map((volume, volumeIndex) => {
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
      return { volume, volumeIndex, geometry };
    });
    for (const [instanceIndex, instance] of object.instances.entries()) {
      const group = new THREE.Group();
      group.matrixAutoUpdate = false;
      group.matrix.fromArray(instance.matrix);
      group.userData.objectId = object.id;
      group.userData.ref = {
        object: objectIndex,
        instance: instanceIndex,
      } satisfies InstanceRef;
      for (const { volume, volumeIndex, geometry } of geometries) {
        const mesh = new THREE.Mesh(geometry, materials.get(volume.type, false, volume.effectiveFilament));
        mesh.matrixAutoUpdate = false;
        mesh.matrix.fromArray(volume.matrix);
        mesh.userData.objectId = object.id;
        mesh.userData.volumeType = volume.type;
        mesh.userData.volumeId = volume.id;
        mesh.userData.volumeIndex = volumeIndex;
        mesh.userData.filament = volume.effectiveFilament;
        mesh.userData.baseGeometry = geometry;
        group.add(mesh);
      }
      groups.push(group);
    }
  }
  return groups;
}

/** Plater edits: updates instance matrices and effective filaments when mesh buffers are unchanged. */
export function updateInstances(models: THREE.Group, scene: Scene): boolean {
  const groups = models.children;
  const matrices = scene.objects.flatMap((object) => object.instances.map((instance) => instance.matrix));
  if (groups.length !== matrices.length) return false;
  groups.forEach((group, index) => group.matrix.fromArray(matrices[index]));
  models.updateMatrixWorld(true);
  const objects = new Map(scene.objects.map((object) => [object.id, object]));
  models.traverse((node) => {
    if (!(node instanceof THREE.Mesh)) return;
    const object = objects.get(node.userData.objectId as number);
    const volume = object?.volumes.find(({ id }) => id === node.userData.volumeId);
    if (volume) {
      node.userData.filament = volume.effectiveFilament;
      node.matrix.fromArray(volume.matrix);
      node.updateMatrixWorld(true);
    }
  });
  return true;
}

/** Color Painting's states: NONE, then filaments 1 to `EnforcerBlockerType::ExtruderMax` (32). */
const PAINT_STATES = [...Array(33).keys()];

/**
 * Assigns each model mesh its geometry and material for the current selection and filament palette. A painted part
 * draws its leaves per state, NONE in the part's filament and state n in filament n, or filament 1 when there is no
 * filament n (GLVolume::simple_render, 3DScene.cpp:708-790).
 */
export function applySelectionMaterials(
  models: THREE.Group,
  materials: ModelMaterials,
  selection: readonly FilamentSelection[],
  objectId: number | null,
  layerHeight?: THREE.Material,
  painted?: PaintedVolumes,
) {
  models.traverse((node) => {
    if (!(node instanceof THREE.Mesh) || node.name === "paint-overlay") return;
    const instance = (node.parent?.userData.ref as InstanceRef | undefined)?.instance ?? 0;
    const selected = selection.some(
      (target) =>
        target.object === node.userData.objectId &&
        (target.volume === undefined || target.volume === node.userData.volumeId) &&
        (target.instance === undefined || target.instance === instance),
    );
    const type = node.userData.volumeType as VolumeType;
    const filament = node.userData.filament as number;
    const paint = type === "ModelPart" ? painted?.geometry(node) : undefined;
    // The base mesh stays for picking and the unpainted faces; painted leaves draw as an overlay mesh.
    let overlay = node.children.find((child) => child.name === "paint-overlay") as THREE.Mesh | undefined;
    if (paint) {
      if (!overlay) {
        overlay = new THREE.Mesh(paint, materials.get(type, selected, filament));
        overlay.name = "paint-overlay";
        overlay.matrixAutoUpdate = false;
        overlay.renderOrder = 1;
        overlay.raycast = () => {};
        node.add(overlay);
      }
      overlay.geometry = paint;
      overlay.material =
        painted?.active === "color"
          ? PAINT_STATES.map((state) => materials.get(type, selected, state || filament))
          : [
              materials.get(type, selected, filament),
              materials.get("SupportEnforcer", selected, 1),
              materials.get("SupportBlocker", selected, 2),
            ];
      overlay.visible = true;
    } else if (overlay) {
      overlay.visible = false;
    }
    node.material =
      node.userData.objectId === objectId && type === "ModelPart" && layerHeight
        ? layerHeight
        : materials.get(type, selected, filament);
  });
}
