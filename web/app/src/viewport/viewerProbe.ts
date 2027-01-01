import type { Scene, SceneInstance } from "@ares-slicer/wasm";

/** Enables E2E FNV-1a viewer probes only under WebDriver automation or explicit `?probes=1`. */
export function viewerProbesEnabled(): boolean {
  const param = new URLSearchParams(window.location.search).get("probes");
  if (param === "1") return true;
  if (param === "0") return false;
  return navigator.webdriver === true;
}

function fnv1a(bytes: Uint8Array, seed = 0x811c9dc5): number {
  let hash = seed;
  for (let index = 0; index < bytes.length; index += 1) {
    hash = Math.imul(hash ^ bytes[index], 0x01000193) >>> 0;
  }
  return hash;
}

/** FNV-1a digest of a volume's Float32 vertex bytes followed by its Uint32 index bytes. */
export function volumeDigest(scene: Scene, volume: Scene["objects"][number]["volumes"][number]): string {
  const positions = scene.positions.subarray(volume.vertexOffset * 3, (volume.vertexOffset + volume.vertexCount) * 3);
  const indices = scene.indices.subarray(volume.indexOffset, volume.indexOffset + volume.indexCount);
  const positionHash = fnv1a(new Uint8Array(positions.buffer, positions.byteOffset, positions.byteLength));
  const indexHash = fnv1a(new Uint8Array(indices.buffer, indices.byteOffset, indices.byteLength), positionHash);
  return indexHash.toString(16).padStart(8, "0");
}

/**
 * The instances the canvas draws: per object in scene order its name and each instance's printable
 * flag and column-major matrix, and per plate its `[object, instance]` positions in that order.
 * Under WebDriver probes the `probe` field also carries full object, volume, mesh digest and plate
 * metadata for comparing a UI edit with an independent core `PlaterSession` run.
 */
export function instancesProbe(scene: Scene | null) {
  if (!scene) return undefined;
  const objects = scene.objects.map(({ name, instances }) => ({
    name,
    instances: instances.map(({ printable, matrix }) => ({ printable, matrix })),
  }));
  const position = ([objectId, instanceId]: readonly number[]) => {
    const at = (instances: SceneInstance[]) =>
      instances.findIndex(({ id }) => id[0] === objectId && id[1] === instanceId);
    const object = scene.objects.findIndex(({ instances }) => at(instances) >= 0);
    return [object, at(scene.objects[object].instances)];
  };
  const probe = viewerProbesEnabled()
    ? {
        objects: scene.objects.map((object) => ({
          id: object.id,
          name: object.name,
          filament: object.filament ?? null,
          enableSupport: object.enableSupport ?? null,
          options: object.options ?? {},
          usedFilaments: object.usedFilaments,
          painted: object.painted,
          isCut: object.isCut === true,
          instances: object.instances.map(({ id, printable, auto_drop, matrix }) => ({
            id,
            printable,
            auto_drop,
            matrix,
          })),
          volumes: object.volumes.map((volume) => ({
            id: volume.id,
            name: volume.name,
            type: volume.type,
            matrix: volume.matrix,
            vertexCount: volume.vertexCount,
            indexCount: volume.indexCount,
            splittable: volume.splittable,
            filament: volume.filament ?? null,
            effectiveFilament: volume.effectiveFilament,
            preciseSeam: volume.preciseSeam ?? null,
            sourceFile: volume.sourceFile ?? "",
            sourceInInches: volume.sourceInInches === true,
            sourceInMeters: volume.sourceInMeters === true,
            isText: volume.isText === true,
            isSvg: volume.isSvg === true,
            digest: volumeDigest(scene, volume),
          })),
        })),
        plates: scene.plates.map(({ id, origin, locked, instances }) => ({
          id,
          origin: origin ?? null,
          locked: locked ?? null,
          instances,
        })),
      }
    : undefined;
  return JSON.stringify({
    objects,
    plates: scene.plates.map((plate) => plate.instances.map(position)),
    wipeTower: scene.wipeTower,
    ...(probe ? { probe } : {}),
  });
}
