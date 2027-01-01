import * as THREE from "three";
import {
  computeShadowLight,
  shadowLightDirection,
  staticLightDirEye,
  type ShadowLight,
  type ShadowMode,
} from "./shadowLight";
import type { ShadowUniforms } from "./objectShader";

const MAP_SIZE = 2048;
const SHADOW_INTENSITY = 0.35;

const DEPTH_VERTEX = `
#include <clipping_planes_pars_vertex>
void main() {
  vec4 worldPosition = modelMatrix * vec4(position, 1.0);
  vec4 mvPosition = viewMatrix * worldPosition;
  gl_Position = projectionMatrix * mvPosition;
  #include <clipping_planes_vertex>
}
`;
const DEPTH_FRAGMENT = `
#include <clipping_planes_pars_fragment>
void main() {
  #include <clipping_planes_fragment>
  gl_FragColor = vec4(0.0);
}
`;

/** `printbed_shadow.vs/.fs` (`resources/shaders/140/printbed_shadow.*`). */
const PLATE_VERTEX = `
varying vec3 worldPos;
void main() {
  worldPos = (modelMatrix * vec4(position, 1.0)).xyz;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}
`;
const PLATE_FRAGMENT = `
uniform sampler2D shadowMap;
uniform mat4 shadowLightVP;
uniform float shadowIntensity;
uniform float shadowMapTexel;
uniform vec4 shadowBounds;
varying vec3 worldPos;

float shadowSample(vec2 uv) {
  if (any(lessThan(uv, vec2(0.0))) || any(greaterThan(uv, vec2(1.0)))) return 1.0;
  return texture2D(shadowMap, uv).r;
}

float shadowOcclusion() {
  vec4 lp = shadowLightVP * vec4(worldPos, 1.0);
  vec3 proj = lp.xyz / lp.w;
  proj = proj * 0.5 + 0.5;
  if (proj.z > 1.0) return 0.0;
  float bias = 0.0004;
  float sum = 0.0;
  for (int x = -2; x <= 2; ++x) {
    for (int y = -2; y <= 2; ++y) {
      float closest = shadowSample(proj.xy + vec2(float(x), float(y)) * shadowMapTexel);
      sum += (proj.z - bias > closest) ? 1.0 : 0.0;
    }
  }
  return sum / 25.0;
}

void main() {
  if (any(lessThan(worldPos.xy, shadowBounds.xy)) || any(greaterThan(worldPos.xy, shadowBounds.zw))) discard;
  float occ = shadowOcclusion();
  if (occ <= 0.0) discard;
  gl_FragColor = vec4(0.0, 0.0, 0.0, shadowIntensity * occ);
}
`;

export interface ToolpathShadowCaster {
  mesh: THREE.Mesh;
  material: THREE.ShaderMaterial;
}

function toolpathCasterBox(caster: ToolpathShadowCaster): THREE.Box3 {
  const geometry = caster.mesh.geometry;
  if (!geometry.boundingBox) geometry.computeBoundingBox();
  return geometry.boundingBox!.clone().applyMatrix4(caster.mesh.matrixWorld);
}

function toolpathSignature(
  caster: ToolpathShadowCaster,
  clippingPlanes: readonly THREE.Plane[],
  light: ShadowLight,
): string {
  const geometry = caster.mesh.geometry as THREE.InstancedBufferGeometry;
  const source = caster.mesh.material as THREE.ShaderMaterial;
  const parts: (string | number)[] = [
    geometry.uuid,
    String(geometry.instanceCount),
    ...caster.mesh.matrixWorld.elements,
    ...light.lightVP.elements,
  ];
  for (const plane of clippingPlanes) parts.push(plane.normal.x, plane.normal.y, plane.normal.z, plane.constant);
  const box = geometry.boundingBox;
  if (box) parts.push(box.min.x, box.min.y, box.min.z, box.max.x, box.max.y, box.max.z);
  const layers = source.uniforms?.uLayers?.value as THREE.Vector2 | undefined;
  if (layers) parts.push(layers.x, layers.y);
  if (source.uniforms?.uHiddenRoles) parts.push(source.uniforms.uHiddenRoles.value as number);
  if (source.uniforms?.uOptions) parts.push(source.uniforms.uOptions.value as number);
  const segments = geometry.getAttribute("aSegment") as THREE.InstancedBufferAttribute | undefined;
  if (segments)
    for (let index = 0; index < geometry.instanceCount; index++) parts.push(segments.array[index] as number);
  return parts.join(",");
}

export function castersBox(casters: readonly THREE.Mesh[]): THREE.Box3 {
  const box = new THREE.Box3();
  for (const mesh of casters) {
    const geometry = mesh.geometry;
    if (!geometry.boundingBox) geometry.computeBoundingBox();
    if (!geometry.boundingBox) continue;
    box.union(geometry.boundingBox.clone().applyMatrix4(mesh.matrixWorld));
  }
  return box;
}

function casterSignature(
  casters: readonly THREE.Mesh[],
  clippingPlanes: readonly THREE.Plane[],
  light: ShadowLight,
): string {
  const parts: (string | number)[] = [];
  for (const plane of clippingPlanes) {
    parts.push(plane.normal.x, plane.normal.y, plane.normal.z, plane.constant);
  }
  for (const mesh of casters) {
    const geometry = mesh.geometry;
    if (!geometry.boundingBox) geometry.computeBoundingBox();
    const position = geometry.getAttribute("position");
    const index = geometry.getIndex();
    parts.push(geometry.uuid, String(position?.count ?? 0), String(index?.count ?? 0), ...mesh.matrixWorld.elements);
    const box = geometry.boundingBox;
    if (box) parts.push(box.min.x, box.min.y, box.min.z, box.max.x, box.max.y, box.max.z);
  }
  parts.push(...light.lightVP.elements);
  return parts.join(",");
}

/**
 * `GLCanvas3D::_render_shadows` (`GLCanvas3D.cpp:9344-9695`): depth map pass, Static cache and
 * the `printbed_shadow` plate receiver. The target and materials are created on first active use,
 * so Realistic View off allocates no shadow texture and issues no shadow draw.
 */
export class ShadowMap {
  readonly #scene: THREE.Scene;
  readonly #shadow: ShadowUniforms;
  readonly #depthScene = new THREE.Scene();
  readonly #camera = new THREE.Camera();
  #target: THREE.WebGLRenderTarget | null = null;
  #depthMaterial: THREE.ShaderMaterial | null = null;
  #plateMaterial: THREE.ShaderMaterial | null = null;
  #plateMesh: THREE.Mesh | null = null;
  #plateKey = "";
  #key: string | null = null;
  #valid = false;
  #passes = 0;
  #casters = 0;
  #lightDirection: [number, number, number] = [0, 0, 0];

  constructor(scene: THREE.Scene, shadow: ShadowUniforms) {
    this.#scene = scene;
    this.#shadow = shadow;
    this.#camera.matrixAutoUpdate = false;
    this.#camera.matrixWorldAutoUpdate = false;
  }

  get passes() {
    return this.#passes;
  }

  get valid() {
    return this.#valid;
  }

  get textureAllocated() {
    return this.#target !== null;
  }

  get casterCount() {
    return this.#casters;
  }

  get lightDirection(): [number, number, number] {
    return this.#lightDirection;
  }

  get depthTexture() {
    return this.#target?.depthTexture ?? null;
  }

  get lightViewProjection() {
    return this.#shadow.shadowLightVP.value;
  }

  #ensureTarget() {
    if (this.#target) return;
    const target = new THREE.WebGLRenderTarget(MAP_SIZE, MAP_SIZE, {
      depthBuffer: true,
      stencilBuffer: false,
      minFilter: THREE.NearestFilter,
      magFilter: THREE.NearestFilter,
      generateMipmaps: false,
    });
    target.texture.generateMipmaps = false;
    target.depthTexture = new THREE.DepthTexture(MAP_SIZE, MAP_SIZE, THREE.UnsignedIntType);
    target.depthTexture.format = THREE.DepthFormat;
    target.depthTexture.minFilter = THREE.NearestFilter;
    target.depthTexture.magFilter = THREE.NearestFilter;
    this.#target = target;
    this.#depthMaterial = new THREE.ShaderMaterial({
      vertexShader: DEPTH_VERTEX,
      fragmentShader: DEPTH_FRAGMENT,
      colorWrite: false,
      depthWrite: true,
      depthTest: true,
      depthFunc: THREE.LessDepth,
      side: THREE.DoubleSide,
      polygonOffset: true,
      polygonOffsetFactor: 4,
      polygonOffsetUnits: 4,
      clipping: true,
    });
    this.#plateMaterial = new THREE.ShaderMaterial({
      vertexShader: PLATE_VERTEX,
      fragmentShader: PLATE_FRAGMENT,
      uniforms: {
        shadowMap: this.#shadow.shadowMap,
        shadowLightVP: this.#shadow.shadowLightVP,
        shadowIntensity: this.#shadow.shadowIntensity,
        shadowMapTexel: this.#shadow.shadowMapTexel,
        shadowBounds: { value: new THREE.Vector4() },
      },
      transparent: true,
      blending: THREE.NormalBlending,
      depthTest: true,
      depthWrite: false,
      depthFunc: THREE.LessEqualDepth,
      polygonOffset: true,
      polygonOffsetFactor: -1,
      polygonOffsetUnits: -1,
      side: THREE.FrontSide,
    });
  }

  #updatePlate(polygon: readonly (readonly [number, number])[], origin: readonly [number, number]) {
    if (!this.#plateMaterial) return;
    const key = `${origin[0]},${origin[1]},${polygon.map(([x, y]) => `${x},${y}`).join(";")}`;
    if (this.#plateMesh && this.#plateKey === key) return;
    if (this.#plateMesh) {
      this.#scene.remove(this.#plateMesh);
      this.#plateMesh.geometry.dispose();
    }
    const shape = new THREE.Shape(polygon.map(([x, y]) => new THREE.Vector2(x + origin[0], y + origin[1])));
    const geometry = new THREE.ShapeGeometry(shape);
    const mesh = new THREE.Mesh(geometry, this.#plateMaterial);
    mesh.matrixAutoUpdate = false;
    mesh.matrixWorldAutoUpdate = false;
    mesh.frustumCulled = false;
    mesh.renderOrder = -90;
    this.#plateMesh = mesh;
    this.#plateKey = key;
    this.#scene.add(mesh);
  }

  #renderDepth(
    renderer: THREE.WebGLRenderer,
    casters: readonly THREE.Mesh[],
    light: ShadowLight,
    clippingPlanes: readonly THREE.Plane[],
    toolpathCaster: ToolpathShadowCaster | null = null,
  ) {
    this.#ensureTarget();
    const target = this.#target!;
    const material = this.#depthMaterial!;
    material.clippingPlanes = [...clippingPlanes];
    this.#camera.matrixWorld.copy(light.lightWorld);
    this.#camera.matrixWorldInverse.copy(light.lightView);
    this.#camera.projectionMatrix.copy(light.lightProjection);
    this.#camera.projectionMatrixInverse.copy(light.lightProjection).invert();
    this.#camera.position.copy(light.eye);
    for (const caster of casters) {
      const proxy = new THREE.Mesh(caster.geometry, material);
      proxy.matrixAutoUpdate = false;
      proxy.matrixWorldAutoUpdate = false;
      proxy.matrix.copy(caster.matrix);
      proxy.matrixWorld.copy(caster.matrixWorld);
      proxy.frustumCulled = false;
      this.#depthScene.add(proxy);
    }
    if (toolpathCaster) {
      const proxy = new THREE.Mesh(toolpathCaster.mesh.geometry, toolpathCaster.material);
      proxy.matrixAutoUpdate = false;
      proxy.matrixWorldAutoUpdate = false;
      proxy.matrix.copy(toolpathCaster.mesh.matrix);
      proxy.matrixWorld.copy(toolpathCaster.mesh.matrixWorld);
      proxy.frustumCulled = false;
      this.#depthScene.add(proxy);
    }
    const previousTarget = renderer.getRenderTarget();
    const previousAutoClear = renderer.autoClear;
    const previousColor = new THREE.Color();
    renderer.getClearColor(previousColor);
    const previousAlpha = renderer.getClearAlpha();
    renderer.setRenderTarget(target);
    renderer.setClearColor(0x000000, 0);
    renderer.autoClear = true;
    renderer.render(this.#depthScene, this.#camera);
    this.#depthScene.clear();
    renderer.setRenderTarget(previousTarget);
    renderer.setClearColor(previousColor, previousAlpha);
    renderer.autoClear = previousAutoClear;
    this.#passes++;
  }

  render(
    renderer: THREE.WebGLRenderer,
    camera: THREE.Camera,
    mode: ShadowMode,
    casters: readonly THREE.Mesh[],
    plateBox: THREE.Box3 | null,
    platePolygon: readonly (readonly [number, number])[],
    plateOrigin: readonly [number, number],
    clippingPlanes: readonly THREE.Plane[],
    toolpathCaster: ToolpathShadowCaster | null = null,
  ) {
    const staticDirEye = mode === "static" ? staticLightDirEye(camera) : null;
    this.#shadow.useStaticLight.value = mode === "static";
    if (staticDirEye) this.#shadow.staticLightDir.value.copy(staticDirEye);
    this.#shadow.shadowIntensity.value = 0;
    this.#shadow.shadowMap.value = null;
    this.#shadow.shadowLightVP.value.identity();
    this.#shadow.shadowMapTexel.value = 1 / MAP_SIZE;
    this.#casters = toolpathCaster ? 1 : casters.length;
    this.#valid = false;
    this.#lightDirection = [0, 0, 0];
    if (mode === "off" || (!toolpathCaster && casters.length === 0) || !plateBox) {
      if (this.#plateMesh) this.#plateMesh.visible = false;
      return;
    }
    const dir = shadowLightDirection(camera, mode);
    this.#lightDirection = [dir.x, dir.y, dir.z];
    const light = computeShadowLight(
      dir,
      toolpathCaster ? toolpathCasterBox(toolpathCaster) : castersBox(casters),
      plateBox,
    );
    if (!light) {
      if (this.#plateMesh) this.#plateMesh.visible = false;
      return;
    }
    const key =
      mode === "static"
        ? toolpathCaster
          ? toolpathSignature(toolpathCaster, clippingPlanes, light)
          : casterSignature(casters, clippingPlanes, light)
        : null;
    if (key !== null && this.#target && key === this.#key) {
      this.#valid = true;
    } else {
      this.#renderDepth(renderer, casters, light, clippingPlanes, toolpathCaster);
      this.#valid = true;
      this.#key = key;
    }
    this.#shadow.shadowMap.value = this.#target!.depthTexture;
    this.#shadow.shadowLightVP.value.copy(light.lightVP);
    this.#shadow.shadowMapTexel.value = 1 / MAP_SIZE;
    this.#shadow.shadowIntensity.value = SHADOW_INTENSITY;
    this.#updatePlate(platePolygon, plateOrigin);
    const plate = this.#plateMesh!;
    (plate.material as THREE.ShaderMaterial).uniforms.shadowBounds.value.copy(light.plateBounds);
    plate.visible = true;
  }

  dispose() {
    if (this.#plateMesh) {
      this.#scene.remove(this.#plateMesh);
      this.#plateMesh.geometry.dispose();
    }
    this.#plateMaterial?.dispose();
    this.#depthMaterial?.dispose();
    this.#target?.dispose();
    this.#plateMesh = null;
    this.#plateMaterial = null;
    this.#depthMaterial = null;
    this.#target = null;
  }
}
