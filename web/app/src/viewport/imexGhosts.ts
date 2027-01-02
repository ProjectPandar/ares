import type { PlateImexGhost } from "@ares-slicer/wasm";
import * as THREE from "three";
import { gouraudMaterial, hexToRgba, parseHex } from "./gouraud";

/** The per-plate ghost heads from `plateImexModes` (`PlateImexState.ghosts`). */
export type GhostHeadsByPlate = readonly (readonly PlateImexGhost[])[] | null;

export type GhostTag = {
  plate: number;
  head: number;
  object: number;
  instance: number;
  filament: number | null;
  color: string;
  material: THREE.ShaderMaterial;
  headMatrix: THREE.Matrix4;
  source: THREE.Group;
};

export type GhostProbe = {
  plate: number;
  head: number;
  object: number;
  instance: number;
  filament: number | null;
  color: string;
  position: [number, number, number];
  center: [number, number, number];
};

/** `IMEX_GHOST_ALPHA` (`PartPlate.cpp:882`): the ghost opacity, stamped with its live colour. */
export const IMEX_GHOST_ALPHA = 0.55;

function filamentColour(filament: number | null, colours: readonly string[]): string {
  if (filament === null) return "#000000";
  return colours[filament - 1] ?? "#000000";
}

/** Drops the ghost groups and their per-head materials; shared geometry stays owned by the models. */
export function clearGhosts(root: THREE.Group) {
  const disposed = new Set<THREE.Material>();
  for (const child of root.children) {
    const tag = child.userData.imexGhost as GhostTag | undefined;
    if (!tag || disposed.has(tag.material)) continue;
    disposed.add(tag.material);
    tag.material.dispose();
  }
  root.clear();
}

/**
 * `PartPlate::calc_imex_ghosts` (`PartPlate.cpp:895-1050`) on the page: one ghost per secondary
 * head and plate instance on the current plate, built from model-part volumes only and sharing
 * the real part's geometry buffers. `update_imex_ghost_transforms` is the per-frame sync below.
 */
export function rebuildGhosts(
  root: THREE.Group,
  models: THREE.Group,
  scene: import("@ares-slicer/wasm").Scene | null,
  currentPlate: number,
  headsByPlate: GhostHeadsByPlate,
  colours: readonly string[],
) {
  clearGhosts(root);
  if (!scene || !headsByPlate) return;
  const heads = headsByPlate[currentPlate] ?? [];
  const plate = scene.plates[currentPlate];
  if (!plate || heads.length === 0) return;

  const sources = new Map<string, THREE.Group>();
  for (const group of models.children) {
    if (!(group instanceof THREE.Group)) continue;
    const ref = group.userData.ref as { object: number; instance: number } | undefined;
    const object = ref ? scene.objects[ref.object] : undefined;
    const instance = ref ? object?.instances[ref.instance] : undefined;
    if (!ref || !instance) continue;
    sources.set(`${group.userData.objectId}:${instance.id[1]}`, group);
  }

  for (const ghost of heads) {
    const color = filamentColour(ghost.filament, colours);
    let material: THREE.ShaderMaterial | null = null;
    for (const [objectId, instanceId] of plate.instances) {
      const source = sources.get(`${objectId}:${instanceId}`);
      if (!source) continue;
      const group = new THREE.Group();
      group.matrixAutoUpdate = false;
      for (const child of source.children) {
        if (!(child instanceof THREE.Mesh) || child.userData.volumeType !== "ModelPart") continue;
        material ??= gouraudMaterial(hexToRgba(parseHex(color, "#000000"), IMEX_GHOST_ALPHA), true);
        material.depthWrite = false;
        material.forceSinglePass = true;
        material.side = THREE.DoubleSide;
        const mesh = new THREE.Mesh(child.geometry, material);
        mesh.matrixAutoUpdate = false;
        mesh.matrix.copy(child.matrix);
        group.add(mesh);
      }
      if (!material || group.children.length === 0) continue;
      const tag: GhostTag = {
        plate: currentPlate,
        head: ghost.head,
        object: objectId,
        instance: instanceId,
        filament: ghost.filament,
        color,
        material,
        headMatrix: new THREE.Matrix4().fromArray(ghost.transform),
        source,
      };
      group.userData.imexGhost = tag;
      root.add(group);
    }
  }
}

/**
 * `PartPlate::update_imex_ghost_transforms` / `update_imex_ghost_colors`
 * (`PartPlate.cpp:1051-1170`): ghost world matrix = head transform * live instance matrix, and
 * colour = the head's live filament colour. Called every frame so a drag needs no core query.
 */
export function syncGhosts(root: THREE.Group, colours: readonly string[]): GhostProbe[] {
  const probes: GhostProbe[] = [];
  for (const child of root.children) {
    const tag = child.userData.imexGhost as GhostTag | undefined;
    if (!tag) continue;
    const color = filamentColour(tag.filament, colours);
    if (tag.color !== color) {
      tag.color = color;
      tag.material.uniforms.uniformColor.value.set(...hexToRgba(parseHex(color, "#000000"), IMEX_GHOST_ALPHA));
    }
    child.matrix.multiplyMatrices(tag.headMatrix, tag.source.matrixWorld);
    child.matrixWorld.copy(child.matrix);
    child.updateMatrixWorld(true);
    const box = new THREE.Box3().setFromObject(child);
    const center = box.getCenter(new THREE.Vector3());
    probes.push({
      plate: tag.plate,
      head: tag.head,
      object: tag.object,
      instance: tag.instance,
      filament: tag.filament,
      color: tag.color,
      position: [child.matrix.elements[12], child.matrix.elements[13], child.matrix.elements[14]],
      center: [center.x, center.y, center.z],
    });
  }
  return probes;
}
