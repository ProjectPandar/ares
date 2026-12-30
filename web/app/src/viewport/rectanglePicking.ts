import type { VolumeType } from "@ares-slicer/wasm";
import * as THREE from "three";
import type { RectangleHit } from "../state/selectionRectangle";

const VERTEX_SHADER = `
void main() {
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}`;

const FRAGMENT_SHADER = `
uniform vec3 id;
void main() {
  gl_FragColor = vec4(id, 1.0);
}`;

function idColor(id: number) {
  return new THREE.Vector3((id & 0xff) / 255, ((id >> 8) & 0xff) / 255, ((id >> 16) & 0xff) / 255);
}

function visible(mesh: THREE.Object3D, root: THREE.Group) {
  if (!root.visible) return false;
  for (let node: THREE.Object3D | null = mesh; node !== null && node !== root.parent; node = node.parent) {
    if (!node.visible) return false;
  }
  return true;
}

type Picked = { mesh: THREE.Mesh; hit: RectangleHit };

/**
 * The rectangle's own small render target (`GLCanvas3D::_rectangular_selection_picking_pass`,
 * `GLCanvas3D.cpp:8457-8640`): a camera view offset covering the rectangle, opaque then
 * transparent volumes with depth testing and no blending, one read of the rectangle's pixels.
 */
export function pickRectangle(
  renderer: THREE.WebGLRenderer,
  camera: THREE.PerspectiveCamera,
  models: THREE.Group,
  canvas: HTMLCanvasElement,
  rectangle: { x0: number; y0: number; x1: number; y1: number },
): RectangleHit[] {
  const bounds = canvas.getBoundingClientRect();
  const left = Math.min(rectangle.x0, rectangle.x1) - bounds.left;
  const top = Math.min(rectangle.y0, rectangle.y1) - bounds.top;
  const width = Math.max(1, Math.round(Math.abs(rectangle.x1 - rectangle.x0)));
  const height = Math.max(1, Math.round(Math.abs(rectangle.y1 - rectangle.y0)));
  const fullWidth = canvas.clientWidth;
  const fullHeight = canvas.clientHeight;
  if (fullWidth <= 0 || fullHeight <= 0) return [];

  models.updateMatrixWorld(true);
  const picked: Picked[] = [];
  models.traverse((node) => {
    if (!(node instanceof THREE.Mesh) || node.name === "paint-overlay" || node.name === "silhouette") return;
    if (!visible(node, models)) return;
    const ref = node.parent?.userData.ref as { object?: number; instance?: number } | undefined;
    if (ref?.object === undefined || ref.instance === undefined) return;
    const objectId = node.userData.objectId as number;
    const volumeId = node.userData.volumeId as number;
    const volumeIndex = node.userData.volumeIndex as number;
    const volumeType = node.userData.volumeType as VolumeType;
    picked.push({
      mesh: node,
      hit: {
        objectId,
        objectIndex: ref.object,
        volumeId,
        volumeIndex,
        instance: ref.instance,
        isModifier: volumeType !== "ModelPart",
      },
    });
  });
  picked.sort(
    (a, b) =>
      a.hit.objectIndex - b.hit.objectIndex || a.hit.volumeIndex - b.hit.volumeIndex || a.hit.instance - b.hit.instance,
  );
  if (picked.length === 0) return [];

  const target = new THREE.WebGLRenderTarget(width, height, {
    depthBuffer: true,
    stencilBuffer: false,
    minFilter: THREE.NearestFilter,
    magFilter: THREE.NearestFilter,
    format: THREE.RGBAFormat,
    type: THREE.UnsignedByteType,
  });
  const opaque = new THREE.Group();
  const transparent = new THREE.Group();
  const materials: THREE.ShaderMaterial[] = [];
  picked.forEach(({ mesh, hit }, index) => {
    const material = new THREE.ShaderMaterial({
      vertexShader: VERTEX_SHADER,
      fragmentShader: FRAGMENT_SHADER,
      uniforms: { id: { value: idColor(index + 1) } },
      side: THREE.DoubleSide,
      depthTest: true,
      depthWrite: true,
      transparent: false,
      blending: THREE.NoBlending,
      toneMapped: false,
    });
    materials.push(material);
    const copy = new THREE.Mesh(mesh.geometry, material);
    copy.matrixAutoUpdate = false;
    copy.matrix.copy(mesh.matrixWorld);
    copy.matrixWorld.copy(mesh.matrixWorld);
    copy.matrixWorldAutoUpdate = false;
    copy.frustumCulled = false;
    (hit.isModifier ? transparent : opaque).add(copy);
  });
  const scene = new THREE.Scene();
  scene.add(opaque, transparent);

  const pickingCamera = camera.clone();
  pickingCamera.setViewOffset(fullWidth, fullHeight, left, top, width, height);
  pickingCamera.updateProjectionMatrix();
  pickingCamera.updateMatrixWorld(true);

  const previousTarget = renderer.getRenderTarget();
  const previousAutoClear = renderer.autoClear;
  const previousColor = renderer.getClearColor(new THREE.Color());
  const previousAlpha = renderer.getClearAlpha();
  const pixels = new Uint8Array(width * height * 4);
  try {
    renderer.setRenderTarget(target);
    renderer.autoClear = false;
    renderer.setClearColor(0x000000, 0);
    renderer.clear(true, true, false);
    transparent.visible = false;
    renderer.render(scene, pickingCamera);
    opaque.visible = false;
    transparent.visible = true;
    renderer.render(scene, pickingCamera);
    renderer.readRenderTargetPixels(target, 0, 0, width, height, pixels);
  } finally {
    renderer.setRenderTarget(previousTarget);
    renderer.autoClear = previousAutoClear;
    renderer.setClearColor(previousColor, previousAlpha);
    target.dispose();
    for (const material of materials) material.dispose();
  }

  const ids = new Set<number>();
  for (let index = 0; index < pixels.length; index += 4) {
    if (pixels[index + 3] === 0) continue;
    const id = pixels[index] | (pixels[index + 1] << 8) | (pixels[index + 2] << 16);
    if (id >= 1 && id <= picked.length) ids.add(id);
  }
  return [...ids].sort((a, b) => a - b).map((id) => picked[id - 1].hit);
}
