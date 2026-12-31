import type { PlatePictures, Scene } from "@ares-slicer/wasm";
import * as THREE from "three";
import type { BedShape } from "./bedShape";
import type { PaintedVolumes } from "./paintedVolumes";
import { adjusted, pickMaterial, rgb, setPickColor, thumbnailMaterial } from "./platePictureShaders";

/** `THUMBNAIL_SIZE_3MF` (Plater.cpp:314) and `PLATE_THUMBNAIL_SMALL_WIDTH`. */
export const PLATE_PICTURE_SIZE = 512;
const VIEW_COUNT = 4;
const BYTES_PER_IMAGE = PLATE_PICTURE_SIZE * PLATE_PICTURE_SIZE * 4;
const EPS = 1e-4;
const ISO_EYE = new THREE.Vector3(-0.5, -0.5, Math.SQRT1_2);
const ISO_UP = new THREE.Vector3(0.5, 0.5, Math.SQRT1_2);

export type PlatePictureKind = "project" | "generic" | "sliced";

export interface PlatePictureSource {
  renderer: THREE.WebGLRenderer;
  models: THREE.Group;
  scene: Scene | null;
  shape: BedShape;
  origins: readonly (readonly [number, number])[];
  painted: PaintedVolumes;
  palette: readonly number[];
  kind: PlatePictureKind;
}

interface VolumeSource {
  matrix: THREE.Matrix4;
  box: THREE.Box3;
  objectId: number;
  instanceId: number;
  identifyId: number;
  filament: number;
  base: THREE.BufferGeometry;
  painted?: THREE.BufferGeometry;
}

interface Entry {
  source: VolumeSource;
  shaded: THREE.Mesh;
  pick: THREE.Mesh;
  materials: THREE.ShaderMaterial[];
}

function collectSources(options: PlatePictureSource): VolumeSource[] {
  const { models, scene, painted } = options;
  if (!scene) return [];
  models.updateMatrixWorld(true);
  const sources: VolumeSource[] = [];
  for (const group of models.children) {
    const objectId = group.userData.objectId as number | undefined;
    if (objectId === undefined) continue;
    const ref = group.userData.ref as { instance: number } | undefined;
    const object = scene.objects.find(({ id }) => id === objectId);
    const instance = object && ref ? object.instances[ref.instance] : undefined;
    if (!object || !instance) continue;
    for (const child of group.children) {
      if (!(child instanceof THREE.Mesh) || child.userData.volumeType !== "ModelPart") continue;
      const base = child.userData.baseGeometry as THREE.BufferGeometry | undefined;
      if (!base) continue;
      base.computeBoundingBox();
      const matrix = child.matrixWorld.clone();
      sources.push({
        matrix,
        box: base.boundingBox!.clone().applyMatrix4(matrix),
        objectId,
        instanceId: instance.id[1],
        identifyId: instance.runtimeIdentifyId ?? instance.identifyId ?? 0,
        filament: Number(child.userData.filament ?? 1) || 1,
        base,
        painted: painted.geometry(child),
      });
    }
  }
  return sources;
}

function plateBounds(shape: BedShape, origin: readonly [number, number]) {
  const xs = shape.polygon.map(([x]) => x);
  const ys = shape.polygon.map(([, y]) => y);
  return {
    minX: Math.min(...xs) + origin[0] - EPS,
    maxX: Math.max(...xs) + origin[0] + EPS,
    minY: Math.min(...ys) + origin[1] - EPS,
    maxY: Math.max(...ys) + origin[1] + EPS,
    maxZ: shape.height + EPS,
  };
}

function cloneForCapture(geometry: THREE.BufferGeometry): THREE.BufferGeometry {
  const copy = geometry.index ? geometry.toNonIndexed() : geometry.clone();
  copy.computeVertexNormals();
  return copy;
}

function boxView(
  camera: THREE.OrthographicCamera,
  center: THREE.Vector3,
  box: THREE.Box3,
  eye: THREE.Vector3,
  up: THREE.Vector3,
) {
  const right = up.clone().cross(eye).normalize();
  const actualUp = eye.clone().cross(right).normalize();
  let minX = Infinity;
  let maxX = -Infinity;
  let minY = Infinity;
  let maxY = -Infinity;
  for (let index = 0; index < 8; index++) {
    const corner = new THREE.Vector3(
      index & 1 ? box.max.x : box.min.x,
      index & 2 ? box.max.y : box.min.y,
      index & 4 ? box.max.z : box.min.z,
    ).sub(center);
    const x = corner.dot(right);
    const y = corner.dot(actualUp);
    minX = Math.min(minX, x);
    maxX = Math.max(maxX, x);
    minY = Math.min(minY, y);
    maxY = Math.max(maxY, y);
  }
  const dx = Math.max((maxX - minX) * 1.025, 1e-6);
  const dy = Math.max((maxY - minY) * 1.025, 1e-6);
  const zoom = Math.min(PLATE_PICTURE_SIZE / dx, PLATE_PICTURE_SIZE / dy);
  const half = PLATE_PICTURE_SIZE / 2 / zoom;
  camera.left = -half;
  camera.right = half;
  camera.top = half;
  camera.bottom = -half;
  const length = box.getSize(new THREE.Vector3()).length();
  const distance = Math.max(1000, length * 2);
  camera.position.copy(center).addScaledVector(eye, distance);
  camera.up.copy(up);
  camera.lookAt(center);
  camera.near = 0.1;
  camera.far = distance * 2 + length * 4;
  camera.updateProjectionMatrix();
}

function topCamera(bounds: ReturnType<typeof plateBounds>): THREE.OrthographicCamera {
  const width = bounds.maxX - bounds.minX;
  const depth = bounds.maxY - bounds.minY;
  const zoom = Math.min(PLATE_PICTURE_SIZE / width, PLATE_PICTURE_SIZE / depth);
  const half = PLATE_PICTURE_SIZE / 2 / zoom;
  const camera = new THREE.OrthographicCamera(-half, half, half, -half, 0.1, 10000);
  const cx = (bounds.minX + bounds.maxX) / 2;
  const cy = (bounds.minY + bounds.maxY) / 2;
  camera.position.set(cx, cy, Math.max(bounds.maxZ, 1000));
  camera.up.set(0, 1, 0);
  camera.lookAt(cx, cy, 0);
  camera.updateProjectionMatrix();
  return camera;
}

function isoCamera(box: THREE.Box3, fallback: ReturnType<typeof plateBounds>): THREE.OrthographicCamera {
  const target = box.clone();
  if (target.isEmpty() || target.getSize(new THREE.Vector3()).lengthSq() === 0) {
    target.set(
      new THREE.Vector3(fallback.minX, fallback.minY, 0),
      new THREE.Vector3(fallback.maxX, fallback.maxY, fallback.maxZ),
    );
  }
  target.min.z = -EPS;
  const size = target.getSize(new THREE.Vector3());
  target.max.x += size.x * 0.01;
  target.min.x -= size.x * 0.01;
  target.max.y += size.y * 0.01;
  target.min.y -= size.y * 0.01;
  target.max.z += size.z * 0.02;
  target.min.z -= size.z * 0.02;
  const center = target.getCenter(new THREE.Vector3());
  const camera = new THREE.OrthographicCamera();
  boxView(camera, center, target, ISO_EYE.clone(), ISO_UP.clone());
  return camera;
}

function filamentColor(palette: number[], index: number): [number, number, number] {
  if (palette.length === 0) return rgb(0x29b2a3);
  return rgb(palette[Math.max(0, Math.min(index, palette.length - 1))]);
}

function setShading(entries: Entry[], palette: number[], banLight: boolean) {
  for (const entry of entries) {
    const source = entry.source;
    const count = palette.length;
    const setColor = (material: THREE.ShaderMaterial, color: [number, number, number], alpha: number) => {
      material.uniforms.uniformColor.value.set(color[0], color[1], color[2], alpha);
      material.uniforms.banLight.value = banLight;
      material.transparent = !banLight;
      material.blending = banLight ? THREE.NoBlending : THREE.NormalBlending;
    };
    if (source.painted) {
      entry.materials.forEach((material, state) => {
        if (state === 0) {
          const index = Math.max(0, Math.min(source.filament - 1, Math.max(0, count - 1)));
          const color = adjusted([...filamentColor(palette, index), 1]);
          const alpha = banLight ? (255 - (count ? index : 0)) / 255 : color[3];
          setColor(material, [color[0], color[1], color[2]], alpha);
        } else {
          const inRange = state <= count;
          const index = inRange ? state - 1 : 0;
          const color = adjusted([...filamentColor(palette, index), 1]);
          const alpha = banLight ? (255 - index) / 255 : color[3];
          setColor(material, [color[0], color[1], color[2]], alpha);
        }
      });
    } else {
      const index = Math.max(0, Math.min(source.filament - 1, Math.max(0, count - 1)));
      const color = adjusted([...filamentColor(palette, index), 1]);
      const extruderIndex = Math.max(0, source.filament - 1);
      const alpha = banLight ? Math.max(0, 255 - extruderIndex) / 255 : color[3];
      setColor(entry.materials[0], [color[0], color[1], color[2]], alpha);
    }
  }
}

function buildEntries(
  captureScene: THREE.Scene,
  visible: VolumeSource[],
): { entries: Entry[]; geometries: THREE.BufferGeometry[] } {
  const geometries: THREE.BufferGeometry[] = [];
  const entries: Entry[] = [];
  for (const source of visible) {
    const shadedGeometry = cloneForCapture(source.painted ?? source.base);
    geometries.push(shadedGeometry);
    const materials: THREE.ShaderMaterial[] = [];
    for (let state = 0; state < (source.painted ? 17 : 1); state++) materials.push(thumbnailMaterial());
    const shaded = new THREE.Mesh(shadedGeometry, source.painted ? materials : materials[0]);
    shaded.matrixAutoUpdate = false;
    shaded.matrix.copy(source.matrix);
    for (const material of materials) material.uniforms.volumeWorldMatrix.value.copy(source.matrix);
    captureScene.add(shaded);
    const pickGeometry = source.painted ? cloneForCapture(source.base) : shadedGeometry;
    if (source.painted) geometries.push(pickGeometry);
    const pickMaterialInstance = pickMaterial();
    setPickColor(pickMaterialInstance, source.identifyId);
    const pick = new THREE.Mesh(pickGeometry, pickMaterialInstance);
    pick.matrixAutoUpdate = false;
    pick.matrix.copy(source.matrix);
    captureScene.add(pick);
    entries.push({ source, shaded, pick, materials });
  }
  return { entries, geometries };
}

/** Renders the four plate views (`GLCanvas3D::render_thumbnail_internal`, `Plater.cpp:20568-20620`). */
export async function capturePlatePictures(options: PlatePictureSource): Promise<PlatePictures | undefined> {
  const { renderer, scene, shape, origins, palette } = options;
  if (!scene || scene.plates.length === 0) return undefined;
  const gl = renderer.getContext();
  if (gl.isContextLost()) return undefined;
  const target = new THREE.WebGLRenderTarget(PLATE_PICTURE_SIZE, PLATE_PICTURE_SIZE, {
    depthBuffer: true,
    stencilBuffer: false,
    samples: 0,
  });
  target.texture.colorSpace = THREE.NoColorSpace;
  const pixels = new Uint8Array(scene.plates.length * VIEW_COUNT * BYTES_PER_IMAGE);
  const captureScene = new THREE.Scene();
  const sources = collectSources(options);
  const colors = [...palette];
  const previousTarget = renderer.getRenderTarget();
  const previousColor = renderer.getClearColor(new THREE.Color());
  const previousAlpha = renderer.getClearAlpha();
  const plates: number[] = [];
  try {
    renderer.setClearColor(0x000000, 0);
    let offset = 0;
    for (const [plateIndex, plate] of scene.plates.entries()) {
      if (gl.isContextLost()) return undefined;
      const origin = origins[plateIndex] ?? plate.origin ?? [0, 0];
      const bounds = plateBounds(shape, origin);
      const members = new Set(plate.instances.map(([object, instance]) => `${object}:${instance}`));
      const visible = sources.filter(
        (source) =>
          members.has(`${source.objectId}:${source.instanceId}`) &&
          source.box.max.z > 0 &&
          source.box.max.z <= bounds.maxZ &&
          source.box.min.x >= bounds.minX &&
          source.box.max.x <= bounds.maxX &&
          source.box.min.y >= bounds.minY &&
          source.box.max.y <= bounds.maxY,
      );
      const volumesBox = new THREE.Box3();
      for (const source of visible) volumesBox.union(source.box);
      const iso = isoCamera(volumesBox, bounds);
      const top = topCamera(bounds);
      const { entries, geometries } = buildEntries(captureScene, visible);
      const render = (camera: THREE.Camera, banLight: boolean, picking: boolean) => {
        for (const entry of entries) {
          entry.shaded.visible = !picking;
          entry.pick.visible = picking;
        }
        if (!picking) setShading(entries, colors, banLight);
        renderer.setRenderTarget(target);
        renderer.render(captureScene, camera);
        renderer.readRenderTargetPixels(
          target,
          0,
          0,
          PLATE_PICTURE_SIZE,
          PLATE_PICTURE_SIZE,
          pixels.subarray(offset, offset + BYTES_PER_IMAGE),
        );
        offset += BYTES_PER_IMAGE;
      };
      render(iso, false, false);
      render(iso, true, false);
      render(top, false, false);
      render(top, true, true);
      plates.push(plate.id);
      captureScene.clear();
      for (const geometry of geometries) geometry.dispose();
      for (const entry of entries) {
        for (const material of entry.materials) material.dispose();
        (entry.pick.material as THREE.Material).dispose();
      }
      await new Promise<void>((resolve) => setTimeout(resolve, 0));
    }
    return { plates, pixels };
  } catch {
    return undefined;
  } finally {
    renderer.setRenderTarget(previousTarget);
    renderer.setClearColor(previousColor, previousAlpha);
    target.dispose();
  }
}
